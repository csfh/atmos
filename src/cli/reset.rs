//! `atmos reset`: takes back what Atmos has changed, this one and the original.
//!
//! atmosd remembers what each setting was before it changed it, and sets it back, unless somebody
//! else has changed it since. Then the files go. Atmos keeps its Hyprland settings in atmos.lua, each
//! on a line that ends in `-- atmos:SETTING`. The original wrote into the user's own files, between
//! `atmos:NAME begin` and `atmos:NAME end`. Only what is marked goes, and every file is copied first.

use std::collections::BTreeMap;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;

use crate::cli::Atmosd;
use crate::cli::install::at;
use crate::cli::service;
use crate::metrics::{Action, Kind, Metric, Reading, Row, State, Value};
use crate::pages::{DisplayChanged, displays_back, label, logged, option_name, write as written};
use crate::paths;

/// The files in `~/.config` that the original writes marked blocks to.
const MARKED: [&str; 6] = [
    "hypr/input.lua",
    "hypr/looknfeel.lua",
    "hypr/monitors.lua",
    "hypr/autostart.lua",
    "hypr/bindings.lua",
    "environment.d/10-atmos.conf",
];
const REQUIRE: &str = r#"require("hypr.atmos")"#;
const REQUIRE_LAYOUT: &str = r#"require("hypr.atmos_layout")"#;

/// Starts the daily look for updates.
const REMINDER: &str = "atmos-updates";
/// What only an administrator can take back. It goes together, so that one password is enough.
struct Rooted {
    path: &'static str,
    /// The settings it is for, which then needn't be set back one by one.
    holds: &'static [Metric],
    undo: &'static str,
}
const TWEAKS: &[Metric] = &[
    Metric::TweaksSwappiness,
    Metric::TweaksCachePressure,
    Metric::TweaksDirtyRatio,
    Metric::TweaksDirtyBackground,
    Metric::TweaksFileWatches,
];
const ROOTED: [Rooted; 3] = [
    Rooted {
        // Kernel settings, read at every start. What the system's own files say counts again, and
        // what they don't mention stays until a restart.
        path: "/etc/sysctl.d/zz-atmos.conf",
        holds: TWEAKS,
        undo: "rm -f /etc/sysctl.d/zz-atmos.conf && sysctl -q --system",
    },
    Rooted {
        // Its first name.
        path: "/etc/sysctl.d/99-atmos.conf",
        holds: TWEAKS,
        undo: "rm -f /etc/sysctl.d/99-atmos.conf && sysctl -q --system",
    },
    Rooted {
        path: "/usr/local/lib/atmos-update",
        holds: &[Metric::SystemAutomaticUpdates],
        undo: "/usr/local/lib/atmos-update remove",
    },
];

/// Something atmosd sets back.
struct Back {
    /// What it is, for the user.
    what: String,
    request: serde_json::Value,
    /// It would be taken back by itself unless it is kept.
    trial: Option<String>,
}

struct Change {
    path: PathBuf,
    /// What happens to it, for the user.
    what: String,
    /// The new text, or None to remove the file.
    text: Option<String>,
}

pub fn run(sure: bool) -> Result<(), String> {
    let config = paths::config().ok_or("HOME is not set")?;
    let state = paths::omarchy_state().ok_or("HOME is not set")?;
    let changes = plan(&config, &state)?;
    let locks = locks(&config, &state);
    let rooted: Vec<_> = ROOTED.iter().filter(|r| Path::new(r.path).is_file()).collect();
    let mut atmosd = Atmosd::connect();
    let (backs, gone) = atmosd.as_mut().map(|atmosd| backs(atmosd, &rooted)).transpose()?.unwrap_or_default();
    if atmosd.is_none() {
        say!("atmosd is not running, so only files can be reset. For the rest, first run `atmos service start`.");
    }
    for why in &gone {
        say!("{why}");
    }
    if changes.is_empty() && locks.is_empty() && backs.is_empty() && rooted.is_empty() {
        say!("Nothing to reset.");
        return Ok(());
    }
    say!("This will:");
    for back in &backs {
        say!("  {}", back.what);
    }
    for change in &changes {
        say!("  {}: {}", change.path.display(), change.what);
    }
    if !locks.is_empty() {
        say!("  remove {} empty lock files", locks.len());
    }
    for r in &rooted {
        say!("  {}: remove, which asks for your password", r.path);
    }
    say!("Recorded history and the installed programs stay.");
    if !sure && !confirmed()? {
        say!("Nothing was changed.");
        return Ok(());
    }

    let mut failed = Vec::new();
    let backup = back_up(&changes)?;
    if let Some(atmosd) = &mut atmosd {
        atmosd.patient();
        for back in &backs {
            let mut done = atmosd.ask(back.request.clone());
            if let (Ok(_), Some(name)) = (&done, &back.trial) {
                done = atmosd.ask(json!({"op": "trials.keep", "key": name}));
            }
            if let Err(reason) = done {
                failed.push(format!("{}: {reason}", back.what));
            }
        }
    }
    if changes.iter().any(|change| change.path.ends_with(format!("{REMINDER}.timer"))) {
        let _ = service::systemctl(&["disable", "--now", &format!("{REMINDER}.timer")]);
    }
    // Setting things back has changed some of the files.
    for change in plan(&config, &state)? {
        match &change.text {
            Some(text) => write(&change.path, text)?,
            None => at(&change.path, fs::remove_file(&change.path))?,
        }
    }
    for lock in &locks {
        at(lock, fs::remove_file(lock))?;
    }
    for folder in ["atmos/profiles", "atmos"] {
        let _ = fs::remove_dir(config.join(folder)); // only when empty
    }
    if !rooted.is_empty()
        && let Err(reason) = undo(&rooted)
    {
        failed.push(format!("{}: {reason}", rooted.iter().map(|r| r.path).collect::<Vec<_>>().join(" and ")));
    }
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = Command::new("hyprctl").arg("reload").stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    if let Some(backup) = backup {
        say!("The files as they were are in {}.", backup.display());
    }
    if failed.is_empty() {
        say!("Done. Reopen Atmos if it is open.");
        return Ok(());
    }
    Err(format!("the rest is done, but this was not:\n  {}", failed.join("\n  ")))
}

fn undo(rooted: &[&Rooted]) -> Result<(), String> {
    match Command::new("pkexec").args(["sh", "-c", &undoing(rooted)]).stdout(Stdio::null()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("permission was denied, or the command failed".into()),
        Err(e) => Err(format!("pkexec: {e}")),
    }
}

/// All of it is tried, whatever fails.
fn undoing(rooted: &[&Rooted]) -> String {
    let each: String = rooted.iter().map(|r| format!("{{ {}; }} || failed=1; ", r.undo)).collect();
    format!("failed=0; {each}exit $failed")
}

fn read_as<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// The settings that still are as Atmos left them and once were something else, and the agents
/// that are connected. Then what to say of the displays that can't be reached.
fn backs(atmosd: &mut Atmosd, rooted: &[&Rooted]) -> Result<(Vec<Back>, Vec<String>), String> {
    #[derive(Deserialize)]
    struct Changed {
        name: String,
        was: String,
        now: String,
        #[serde(default)]
        was_called: Option<String>,
    }
    // Without a history there is nothing to go by.
    let Ok(mut answer) = atmosd.ask(json!({"op": "metrics.changed"})) else { return Ok(Default::default()) };
    let mut settings = match answer["changed"].take() {
        serde_json::Value::Array(all) => all,
        _ => Vec::new(),
    };
    let displays: Vec<_> = settings.extract_if(.., |c| c["of"].is_string()).collect();
    let displays: Vec<DisplayChanged> = displays.into_iter().map(read_as).collect::<Result<_, _>>()?;
    let changed: Vec<Changed> = settings.into_iter().map(read_as).collect::<Result<_, _>>()?;
    let mut found: Vec<_> = changed
        .iter()
        .filter_map(|c| {
            let metric = Metric::from_name(&c.name).filter(|m| m.writable())?;
            Some((metric, logged(metric, &c.was)?, logged(metric, &c.now)?, c.was_called.as_deref()))
        })
        .filter(|(metric, ..)| !rooted.iter().any(|r| r.holds.contains(metric)))
        .collect();
    // A theme brings a font, a wallpaper and more of its own, so it goes first.
    found.sort_by_key(|(metric, ..)| *metric != Metric::AppearanceTheme);
    let mut names: Vec<_> =
        found.iter().map(|(metric, ..)| metric.name()).chain([Metric::AgentsInstalled.name()]).collect();
    if !displays.is_empty() {
        names.extend([Metric::DisplaysConnected.name(), Metric::DisplaysLight.name()]);
    }
    let mut readings: BTreeMap<_, _> = atmosd.readings(&names)?.into_iter().collect();

    let (mut backs, mut out_of_reach) = (Vec::new(), Vec::new());
    for (metric, was, now, called) in found {
        let Some(reading) = readings.get(metric.name()).filter(|r| r.state == State::Ok) else { continue };
        let Some(value) = reading.value().filter(|value| same(metric, value, &now) && !same(metric, value, &was))
        else {
            continue;
        };
        let title = label(metric.name()).unwrap_or_else(|| metric.name().into());
        let named = |value: &Value| match value {
            Value::Text(text) if metric.kind() == Kind::Choice => option_name(reading, metric, text),
            _ => written(metric, value),
        };
        // As a headset that is unplugged. A wallpaper may only be there once its theme is back.
        let stays = metric != Metric::AppearanceWallpaper;
        let missing =
            |text: &str| stays && !reading.options.is_empty() && reading.options.iter().all(|o| o.value != text);
        if let Value::Text(text) = &was
            && missing(text)
        {
            let name = called.map_or_else(|| named(&was), Into::into);
            out_of_reach.push(format!("{name} is not available, so {title} can't be set back to it."));
            continue;
        }
        backs.push(Back {
            what: format!("set {title} back from {} to {}", named(value), named(&was)),
            trial: metric.on_trial().then(|| metric.name().into()),
            request: json!({"op": "metrics.set", "key": metric.name(), "value": was}),
        });
    }
    let agents = readings.remove(Metric::AgentsInstalled.name()).unwrap_or_default();
    for agent in agents.rows.iter().filter(|agent| agent["connected"] == true) {
        backs.push(Back {
            what: format!("disconnect {}", agent["name"].as_str().unwrap_or_default()),
            trial: None,
            request: json!({"op": "actions.run", "key": "agents.connect", "value": {"id": agent["id"], "on": false}}),
        });
    }
    let (all, light) = (rows(&readings), rows(&readings));
    let (ours, gone) = displays_back(&displays, &all, &light);
    out_of_reach.extend(gone);
    backs.extend(ours.into_iter().map(|(what, call)| Back {
        what,
        trial: match call.action {
            Action::DisplaysSetBrightness => None,
            // It is one change, whatever the places are.
            Action::DisplaysArrange => Some(call.action.name().into()),
            _ => Some(call.key()),
        },
        request: call.request(),
    }));
    Ok((backs, out_of_reach))
}

fn rows<R: Row>(readings: &BTreeMap<String, Reading>) -> Vec<R> {
    let all = readings.get(R::METRIC.name()).into_iter().flat_map(|reading| &reading.rows);
    all.filter_map(|row| R::deserialize(row).ok()).collect()
}

/// A machine may round what it is given, so a level is the same within a step.
fn same(metric: Metric, a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => (a - b).abs() < metric.range().map_or(1e-9, |(_, _, step)| step),
        _ => a == b,
    }
}

fn confirmed() -> Result<bool, String> {
    if !std::io::stdin().is_terminal() {
        return Err("nothing was changed. Without a terminal to ask in, add --yes to go ahead".into());
    }
    print!("Go ahead? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}

/// Everything that is to change. hyprland.lua comes first: Hyprland reloads on every write, and
/// must not look for a file that has just gone.
fn plan(config: &Path, state: &Path) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    let hypr = config.join("hypr");

    let window = hypr.join("atmos.lua");
    let rest = read(&window)?.map(|text| unmarked(&window, &text)).transpose()?;
    let window_goes = rest.as_ref().is_none_or(|(rest, _)| only_the_window(rest));

    let main = hypr.join("hyprland.lua");
    if let Some(text) = read(&main)? {
        let own = |line: &str| line.trim() == REQUIRE_LAYOUT || window_goes && line.trim() == REQUIRE;
        if text.lines().any(own) {
            let text = text.split_inclusive('\n').filter(|line| !own(line)).collect();
            changes.push(Change { path: main, what: "stop loading the Atmos files".into(), text: Some(text) });
        }
    }
    match rest {
        Some(_) if window_goes => changes.push(Change { path: window, what: "remove".into(), text: None }),
        Some((rest, names)) if !names.is_empty() => changes.push(taken_out(window, rest, &names)),
        _ => {}
    }
    for name in MARKED {
        let path = config.join(name);
        let Some(text) = read(&path)? else { continue };
        let (rest, names) = unmarked(&path, &text)?;
        if names.is_empty() {
            continue;
        }
        // Nothing else was ever in the file that the original made itself.
        if rest.trim().is_empty() && name.starts_with("environment.d") {
            changes.push(Change { path, what: "remove".into(), text: None });
        } else {
            changes.push(taken_out(path, rest, &names));
        }
    }
    let units = config.join("systemd/user");
    let mut ours = vec![
        hypr.join("atmos_layout.lua"),
        config.join("atmos/atmosd.json"),
        config.join("atmos/settings.json"),
        config.join("atmos/window.json"),
        config.join("atmos/channel"),
        state.join("atmos-favorites.json"),
        state.join("atmos-presentation.json"),
    ];
    ours.retain(|path| path.is_file());
    ours.extend(files(&config.join("atmos/profiles"), |_| true));
    let made = |mark: &'static str| move |path: &Path| fs::read_to_string(path).is_ok_and(|text| text.contains(mark));
    ours.extend(files(&config.join("autostart"), made("X-Atmos=true\n")));
    ours.extend(files(&units, |path| {
        path.file_stem() == Some(REMINDER.as_ref()) && made("# Written by Atmos.\n")(path)
    }));
    changes.extend(ours.into_iter().map(|path| Change { path, what: "remove".into(), text: None }));
    Ok(changes)
}

/// The files in `folder` that `wanted` picks, by name.
fn files(folder: &Path, wanted: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut found: Vec<_> = entries.filter(|path| path.is_file() && wanted(path)).collect();
    found.sort();
    found
}

fn taken_out(path: PathBuf, rest: String, names: &[String]) -> Change {
    Change { path, what: format!("remove the Atmos settings for {}", names.join(", ")), text: Some(rest) }
}

fn read(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    at(path, fs::read_to_string(path)).map(Some)
}

/// `atmos:NAME WHICH` alone in a comment, as the original writes it.
fn mark<'a>(line: &'a str, which: &str) -> Option<&'a str> {
    let line = line.trim();
    let comment = line.strip_prefix("--").or_else(|| line.strip_prefix('#'))?;
    let name = comment.trim().strip_prefix("atmos:")?.strip_suffix(which)?.strip_suffix(' ')?;
    (!name.contains(' ')).then_some(name)
}

/// The setting on a line of atmos.lua, which says so at its end.
fn marked_line(line: &str) -> Option<&str> {
    let (_, name) = line.trim_end().rsplit_once(" -- atmos:")?;
    (!name.is_empty() && !name.contains(char::is_whitespace)).then_some(name)
}

/// `text` without its marked blocks and lines, and their names. A block without an end is an error: where the
/// user's own lines begin again can't be known.
fn unmarked(path: &Path, text: &str) -> Result<(String, Vec<String>), String> {
    let mut names = Vec::new();
    let mut kept: Vec<&str> = Vec::new();
    let mut lines = text.lines();
    let mut after_block = false;
    while let Some(line) = lines.next() {
        if let Some(name) = mark(line, "begin") {
            if !lines.any(|line| mark(line, "end") == Some(name)) {
                return Err(format!(
                    "{} has a line `{}` but no matching end, so nothing was changed. Fix that by hand first",
                    path.display(),
                    line.trim()
                ));
            }
            names.push(name.to_string());
            while kept.last().is_some_and(|line| line.trim().is_empty()) {
                kept.pop();
            }
            after_block = true;
            continue;
        }
        if let Some(name) = marked_line(line) {
            names.push(name.to_string());
            continue;
        }
        if after_block {
            if line.trim().is_empty() {
                continue;
            }
            if !kept.is_empty() {
                kept.push("");
            }
            after_block = false;
        }
        kept.push(line);
    }
    if names.is_empty() {
        return Ok((text.to_string(), names));
    }
    let mut rest = kept.join("\n");
    if !rest.is_empty() {
        rest.push('\n');
    }
    Ok((rest, names))
}

/// Whether nothing but the rules for the original's window is left of atmos.lua.
fn only_the_window(text: &str) -> bool {
    let code = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("--"));
    code.into_iter().all(|line| line.starts_with(r#"o.window("dev.csfh.atmos""#))
}

/// The lock files the original leaves next to everything it writes.
fn locks(config: &Path, state: &Path) -> Vec<PathBuf> {
    let folders = ["", "atmos", "hypr", "omarchy", "environment.d"].map(|name| config.join(name));
    let folders = folders.into_iter().chain([state.to_path_buf(), state.join("toggles/hypr")]);
    let entries = folders.flat_map(|dir| fs::read_dir(dir).into_iter().flatten());
    let mut locks: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".atmos.lock"))
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() == 0))
        .map(|e| e.path())
        .collect();
    locks.sort();
    locks
}

/// Copies the files that are about to change to a new folder, laid out as in the home directory.
fn back_up(changes: &[Change]) -> Result<Option<PathBuf>, String> {
    if changes.is_empty() {
        return Ok(None);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let folder = paths::state().ok_or("HOME is not set")?.join(format!("before-reset-{now}"));
    for change in changes {
        let place = change.path.strip_prefix(&home).or_else(|_| change.path.strip_prefix("/")).unwrap_or(&change.path);
        let copy = folder.join(place);
        if let Some(dir) = copy.parent() {
            at(dir, fs::create_dir_all(dir))?;
        }
        at(&copy, fs::copy(&change.path, &copy))?;
    }
    Ok(Some(folder))
}

/// Replaces a file whole and keeps its permissions. A link, as dotfile managers make, stays one.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let real = at(path, path.canonicalize())?;
    let mut name = real.file_name().unwrap_or_default().to_owned();
    name.push(".atmos-new");
    let new = real.with_file_name(name);
    at(&new, fs::write(&new, text))?;
    at(&new, fs::metadata(&real).and_then(|m| fs::set_permissions(&new, m.permissions())))?;
    at(&real, fs::rename(&new, &real))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_marked_blocks_are_taken_out() {
        let out = |text: &str| unmarked(Path::new("f"), text);
        let (rest, names) =
            out("a\n\n-- atmos:look begin\nx\n-- atmos:look end\n\nb\n\n\nc\n# atmos:env begin\ny\n# atmos:env end\n")
                .unwrap();
        assert_eq!((rest.as_str(), names), ("a\n\nb\n\n\nc\n", vec!["look".to_string(), "env".into()]));
        // Mentions of Atmos that aren't marks, and a file without a last newline, stay as they are.
        let own = "-- see atmos:look begin\nlocal atmos = 1  \n\n\n-- atmos:look end";
        assert_eq!(out(own).unwrap(), (own.to_string(), vec![]));
        assert_eq!(out("-- atmos:look begin\nx\n-- atmos:look end").unwrap().0, "");
        let lines = "-- Settings changed in Atmos.\nhl.config({ a = 1 }) -- atmos:general.a\nmine() -- see atmos:a\n";
        let (rest, names) = out(lines).unwrap();
        assert_eq!(
            (rest.as_str(), names),
            ("-- Settings changed in Atmos.\nmine() -- see atmos:a\n", vec!["general.a".into()])
        );
        for open in ["a\n-- atmos:look begin\nmine\n", "-- atmos:look begin\n-- atmos:input end\n"] {
            assert!(out(open).unwrap_err().contains("no matching end"));
        }
    }

    #[test]
    fn what_needs_a_password_is_undone_in_one_go() {
        let script = |undo: &'static str| Rooted { path: "", holds: &[], undo };
        let run = |all: &[&Rooted]| Command::new("sh").args(["-c", &undoing(all)]).output().unwrap();
        let out = run(&[&script("echo one && false"), &script("echo two")]);
        assert_eq!((String::from_utf8(out.stdout).unwrap().as_str(), out.status.code()), ("one\ntwo\n", Some(1)));
        assert!(run(&[&script("true")]).status.success());
    }
}

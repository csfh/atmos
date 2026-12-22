//! `atmos reset`: takes back what Atmos has changed, this one and the original.
//!
//! The original wrote its settings into the user's own Hyprland files, between `atmos:NAME begin`
//! and `atmos:NAME end`. Only what is between such marks goes. Every file is copied before it
//! changes.

use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::install::at;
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
    if changes.is_empty() && locks.is_empty() {
        println!("Nothing to reset.");
        return Ok(());
    }
    println!("This will:");
    for change in &changes {
        println!("  {}: {}", change.path.display(), change.what);
    }
    if !locks.is_empty() {
        println!("  remove {} empty lock files", locks.len());
    }
    println!("Recorded history and the installed programs stay.");
    if !sure && !confirmed()? {
        println!("Nothing was changed.");
        return Ok(());
    }

    let backup = back_up(&changes)?;
    for change in &changes {
        match &change.text {
            Some(text) => write(&change.path, text)?,
            None => at(&change.path, fs::remove_file(&change.path))?,
        }
    }
    for lock in &locks {
        at(lock, fs::remove_file(lock))?;
    }
    let _ = fs::remove_dir(config.join("atmos")); // only when empty
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = Command::new("hyprctl").arg("reload").stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    println!("Done. Reopen Atmos if it is open.");
    if let Some(backup) = backup {
        println!("The files as they were are in {}.", backup.display());
    }
    Ok(())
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
    for path in [
        hypr.join("atmos_layout.lua"),
        config.join("atmos/settings.json"),
        config.join("atmos/channel"),
        state.join("atmos-favorites.json"),
        state.join("atmos-presentation.json"),
    ] {
        if path.is_file() {
            changes.push(Change { path, what: "remove".into(), text: None });
        }
    }
    Ok(changes)
}

fn taken_out(path: PathBuf, rest: String, names: &[String]) -> Change {
    Change { path, what: format!("take out the Atmos settings for {}", names.join(", ")), text: Some(rest) }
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

/// `text` without its marked blocks, and their names. A block without an end is an error: where the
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
        let (rest, names) = out("a\n\n-- atmos:look begin\nx\n-- atmos:look end\n\nb\n\n\nc\n# atmos:env begin\ny\n# atmos:env end\n").unwrap();
        assert_eq!((rest.as_str(), names), ("a\n\nb\n\n\nc\n", vec!["look".to_string(), "env".into()]));
        // Mentions of Atmos that aren't marks, and a file without a last newline, stay as they are.
        let own = "-- see atmos:look begin\nlocal atmos = 1  \n\n\n-- atmos:look end";
        assert_eq!(out(own).unwrap(), (own.to_string(), vec![]));
        assert_eq!(out("-- atmos:look begin\nx\n-- atmos:look end").unwrap().0, "");
        for open in ["a\n-- atmos:look begin\nmine\n", "-- atmos:look begin\n-- atmos:input end\n"] {
            assert!(out(open).unwrap_err().contains("no matching end"));
        }
    }
}

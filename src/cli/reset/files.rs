//! What goes from the user's files, and what goes whole.

use std::fs;
use std::path::{Path, PathBuf};

use super::REMINDER;
use super::marks::{only_the_window, unmarked};
use crate::cli::install::at;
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

pub(super) struct Change {
    pub(super) path: PathBuf,
    /// What happens to it, for the user.
    pub(super) what: String,
    /// The new text, or None to remove the file.
    pub(super) text: Option<String>,
}

/// Everything that is to change. hyprland.lua comes first: Hyprland reloads on every write, and
/// must not look for a file that has just gone.
pub(super) fn plan(config: &Path, state: &Path) -> Result<Vec<Change>, String> {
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
        config.join("pipewire/pipewire.conf.d/atmos.conf"),
        config.join("uwsm/env.d/90-atmos-graphics.conf"),
        state.join("atmos-favorites.json"),
        state.join("atmos-presentation.json"),
    ];
    // How each webcam was set, for when it is plugged in again.
    ours.extend(paths::state().map(|own| own.join("cameras.json")));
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

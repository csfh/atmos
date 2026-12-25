//! `atmos reset`: takes back what Atmos has changed, this one and the original.
//!
//! atmosd remembers what each setting was before it changed it, and sets it back, unless somebody
//! else has changed it since. Then the files go. Atmos keeps its Hyprland settings in atmos.lua, each
//! on a line that ends in `-- atmos:SETTING`. The original wrote into the user's own files, between
//! `atmos:NAME begin` and `atmos:NAME end`. Only what is marked goes, and every file is copied first.

mod files;
mod marks;
mod settings;
#[cfg(test)]
mod tests;
mod writing;

use std::fs;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::json;

use crate::cli::install::at;
use crate::cli::{Atmosd, service};
use crate::metrics::Metric;
use crate::paths;
use files::plan;
use settings::{backs, undo};
use writing::{back_up, locks, write};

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

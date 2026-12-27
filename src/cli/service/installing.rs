//! Making atmosd start at login, and undoing that.

use std::fs;
use std::path::Path;

use super::running::{begin, end};
use super::systemctl::systemctl;
use super::unit::{installed, unit};
use crate::cli::folders;
use crate::cli::install::at;
use crate::paths::UNIT;

/// Makes `atmosd` start at login, and now.
pub fn install(atmosd: &Path) -> Result<(), String> {
    let file = folders::service().ok_or("HOME is not set")?;
    let unit = unit(atmosd)?;
    if file.exists() && installed().is_err() {
        return Err(format!("{} belongs to something else. Remove it first", file.display()));
    }
    systemctl(&["--version"])?;
    if let Some(dir) = file.parent() {
        at(dir, fs::create_dir_all(dir))?;
    }
    at(&file, fs::write(&file, unit))?;
    end()?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", UNIT])?;
    begin()?;
    say!("atmosd is running and starts at login.");
    Ok(())
}

/// Stops and removes the service. False when there was none.
pub fn uninstall() -> Result<bool, String> {
    let Some(file) = folders::service().filter(|_| installed().is_ok()) else {
        return Ok(false);
    };
    if let Err(e) = systemctl(&["disable", UNIT]) {
        eprintln!("atmos: the service was not disabled: {e}");
    }
    end()?;
    at(&file, fs::remove_file(&file))?;
    say!("Removed {}", file.display());
    let _ = systemctl(&["daemon-reload"]);
    Ok(true)
}

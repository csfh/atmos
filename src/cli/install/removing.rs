//! `atmos uninstall`.

use std::fs;

use super::at;
use super::places::Places;
use crate::cli::{folders, service};

pub fn uninstall() -> Result<(), String> {
    let places = Places::own()?;
    let mut files = places.entries();
    files.extend([places.atmos.clone(), places.programs.join("atmosd")]);
    files.retain(|path| path.symlink_metadata().is_ok());
    let service = service::uninstall()?;
    if files.is_empty() && !service {
        say!("Atmos is not installed.");
        return Ok(());
    }
    service::end()?; // one that a window started, without the service
    for path in &files {
        at(path, fs::remove_file(path))?;
        say!("Removed {}", path.display());
    }
    // Only when empty: anything else in there isn't ours.
    let _ = fs::remove_dir(&places.programs);
    let _ = places.programs.parent().map(fs::remove_dir);
    let kept = folders::state().map(|dir| dir.display().to_string()).unwrap_or_default();
    say!("Your settings are kept, and the history in {kept}.");
    Ok(())
}

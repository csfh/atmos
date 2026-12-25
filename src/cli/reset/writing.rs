//! Changing files, with a copy of each kept.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::files::Change;
use crate::cli::install::at;
use crate::paths;

/// The lock files the original leaves next to everything it writes.
pub(super) fn locks(config: &Path, state: &Path) -> Vec<PathBuf> {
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
pub(super) fn back_up(changes: &[Change]) -> Result<Option<PathBuf>, String> {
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
pub(super) fn write(path: &Path, text: &str) -> Result<(), String> {
    let real = at(path, path.canonicalize())?;
    let mut name = real.file_name().unwrap_or_default().to_owned();
    name.push(".atmos-new");
    let new = real.with_file_name(name);
    at(&new, fs::write(&new, text))?;
    at(&new, fs::metadata(&real).and_then(|m| fs::set_permissions(&new, m.permissions())))?;
    at(&real, fs::rename(&new, &real))
}

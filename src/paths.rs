//! What the window and the commands call things alike, and where both reach atmosd.

use std::path::PathBuf;

/// What the folders of Atmos are called.
pub const ID: &str = "atmos";
/// What the desktop knows the window as.
pub const APP_ID: &str = "dev.csfh.atmos";
/// The systemd user unit atmosd runs in, whether installed or started by `atmos` without that.
pub const UNIT: &str = "atmosd";

/// A folder that the session names, if it does.
pub fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

/// One of the folders that programs keep their things in, which the session may name.
pub fn home(name: &str, default: &str) -> Option<PathBuf> {
    var(name).or_else(|| Some(var("HOME")?.join(default)))
}

/// The history, and how the window looked last.
pub fn state() -> Option<PathBuf> {
    Some(home("XDG_STATE_HOME", ".local/state")?.join(ID))
}

/// Where windows and commands reach atmosd.
pub fn socket() -> Option<PathBuf> {
    Some(var("XDG_RUNTIME_DIR")?.join(ID).join("atmosd.sock"))
}

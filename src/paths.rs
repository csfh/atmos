//! Where Atmos keeps its things. The original Atmos, written in QML, uses some of the same places;
//! [`crate::install`] and [`crate::service`] keep out of its way.

use std::path::PathBuf;

const ID: &str = "atmos";
/// What the desktop knows the window as.
pub const APP_ID: &str = "dev.csfh.atmos";
/// The systemd user unit atmosd runs in, whether installed or started by a window.
pub const UNIT: &str = "atmosd";

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

fn home(name: &str, default: &str) -> Option<PathBuf> {
    var(name).or_else(|| Some(var("HOME")?.join(default)))
}

/// Where windows and commands reach atmosd.
pub fn socket() -> Option<PathBuf> {
    Some(var("XDG_RUNTIME_DIR")?.join(ID).join("atmosd.sock"))
}

/// The history.
pub fn state() -> Option<PathBuf> {
    Some(home("XDG_STATE_HOME", ".local/state")?.join(ID))
}

/// The installed programs.
pub fn programs() -> Option<PathBuf> {
    Some(home("XDG_DATA_HOME", ".local/share")?.join(ID).join("bin"))
}

/// The entries of the app launcher.
pub fn launchers() -> Option<PathBuf> {
    Some(home("XDG_DATA_HOME", ".local/share")?.join("applications"))
}

/// What the shell finds by name.
pub fn commands() -> Option<PathBuf> {
    Some(var("HOME")?.join(".local/bin"))
}

pub fn config() -> Option<PathBuf> {
    home("XDG_CONFIG_HOME", ".config")
}

/// Omarchy's state, where the original Atmos keeps some of its own.
pub fn omarchy_state() -> Option<PathBuf> {
    Some(home("XDG_STATE_HOME", ".local/state")?.join("omarchy"))
}

/// The unit file of the login service.
pub fn service() -> Option<PathBuf> {
    Some(config()?.join("systemd/user").join(format!("{UNIT}.service")))
}

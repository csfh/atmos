//! Where Atmos keeps its things. The original Atmos, written in QML, uses some of the same places;
//! [`crate::cli::install`] and [`crate::cli::service`] keep out of its way.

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

/// A path as it is written in a sentence, with `~` for the home folder.
pub fn short(path: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    shortened(path, &home)
}

fn shortened(path: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    match path.strip_prefix(home).filter(|_| !home.is_empty()) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => path.into(),
    }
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

/// What can be made again.
pub fn cache() -> Option<PathBuf> {
    Some(home("XDG_CACHE_HOME", ".cache")?.join(ID))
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

/// What the window remembers about itself.
pub fn window() -> Option<PathBuf> {
    Some(config()?.join(ID).join("window.json"))
}

/// Omarchy's state, where the original Atmos keeps some of its own.
pub fn omarchy_state() -> Option<PathBuf> {
    Some(home("XDG_STATE_HOME", ".local/state")?.join("omarchy"))
}

/// The unit file of the login service.
pub fn service() -> Option<PathBuf> {
    Some(config()?.join("systemd/user").join(format!("{UNIT}.service")))
}

/// The atmosd that came with this program: next to it, or in `bin` of the source.
pub fn atmosd() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok()?.parent()?.join("atmosd");
    [beside, PathBuf::from("bin/atmosd")].into_iter().find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_is_a_tilde() {
        for home in ["/home/me", "/home/me/"] {
            assert_eq!(shortened("/home/me/Shots", home), "~/Shots");
            assert_eq!(shortened("/home/me", home), "~");
            assert_eq!(shortened("/home/mercy/Shots", home), "/home/mercy/Shots");
            assert_eq!(shortened("/mnt/home/me", home), "/mnt/home/me");
        }
        assert_eq!(shortened("/srv", ""), "/srv");
        assert_eq!(shortened("/srv", "/"), "/srv");
    }
}

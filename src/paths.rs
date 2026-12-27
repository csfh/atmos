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

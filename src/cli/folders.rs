//! Where Atmos keeps its things. The original Atmos, written in QML, uses some of the same places; [`super::install`]
//! and [`super::service`] keep out of its way.

use std::path::{Path, PathBuf};

use crate::paths::{ID, UNIT, var};

fn home(name: &str, default: &str) -> Option<PathBuf> {
    var(name).or_else(|| Some(var("HOME")?.join(default)))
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

/// The unit file of the login service.
pub fn service() -> Option<PathBuf> {
    Some(config()?.join("systemd/user").join(format!("{UNIT}.service")))
}

/// The atmosd that came with this program: next to it, or in `bin` of the source that it was built in.
pub fn atmosd() -> Option<PathBuf> {
    atmosd_of(&std::env::current_exe().ok()?).into_iter().find(|file| file.is_file())
}

fn atmosd_of(program: &Path) -> Vec<PathBuf> {
    let beside = program.with_file_name("atmosd");
    let built = program.ancestors().find(|folder| folder.ends_with("target"));
    [beside].into_iter().chain(built.map(|target| target.with_file_name("bin").join("atmosd"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atmosd_is_never_looked_for_where_atmos_was_started() {
        let of = |program: &str| atmosd_of(Path::new(program));
        assert_eq!(of("/home/me/.local/share/atmos/bin/atmos"), [Path::new("/home/me/.local/share/atmos/bin/atmosd")]);
        let built = ["/src/atmos/target/debug/atmosd", "/src/atmos/bin/atmosd"].map(Path::new);
        assert_eq!(of("/src/atmos/target/debug/atmos"), built);
    }
}

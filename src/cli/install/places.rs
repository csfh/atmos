//! Where everything goes.

use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::folders;
use crate::cli::original;

pub(super) struct Places {
    pub(super) programs: PathBuf,
    /// The installed window, which everything else points at.
    pub(super) atmos: PathBuf,
    pub(super) commands: PathBuf,
    pub(super) launchers: PathBuf,
}

impl Places {
    pub(super) fn find() -> Result<Places, String> {
        let find = || {
            let programs = folders::programs()?;
            Some(Places {
                atmos: programs.join("atmos"),
                programs,
                commands: folders::commands()?,
                launchers: folders::launchers()?,
            })
        };
        find().ok_or("HOME is not set".into())
    }

    /// Where the original Atmos is, whose command, launcher entry and programs have the same names as these.
    pub(super) fn original(&self) -> Option<&Path> {
        self.programs.parent().filter(|folder| original::is_in(folder))
    }

    /// These, of which none may be the original's.
    pub(super) fn own() -> Result<Places, String> {
        let places = Places::find()?;
        match places.original() {
            Some(folder) => Err(format!(
                "the original Atmos is installed in {}. `atmos install` puts this one in its place",
                folder.display()
            )),
            None => Ok(places),
        }
    }

    pub(super) fn owns_command(&self, path: &Path) -> bool {
        fs::read_link(path).is_ok_and(|target| target == self.atmos)
    }

    pub(super) fn owns_launcher(&self, path: &Path) -> bool {
        let own = format!("TryExec={}", self.atmos.display());
        path.extension().is_some_and(|e| e == "desktop")
            && fs::read_to_string(path).is_ok_and(|text| text.lines().any(|line| line == own))
    }

    /// The commands and launcher entries of this install, under whatever name.
    pub(super) fn entries(&self) -> Vec<PathBuf> {
        let list = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
        let commands = list(&self.commands).filter(|path| self.owns_command(path));
        commands.chain(list(&self.launchers).filter(|path| self.owns_launcher(path))).collect()
    }
}

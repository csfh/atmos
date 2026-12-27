//! The original Atmos, a Quickshell app with a program called ratmos. `atmos install` takes its place: it had the
//! same folder, command and launcher entry. Its settings are in the user's own files, where they go on working.
//!
//! It is only moved aside at first, so that it is back as it was if this one can't be installed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::folders;
use crate::cli::install::at;
use crate::cli::service::systemctl;

/// Its services, each before what it needs, which is the order to stop them in.
const UNITS: [&str; 3] = ["ratmos-sampler.service", "ratmos.service", "ratmos.socket"];
/// The one that a window started by itself.
const BY_WINDOW: &str = "ratmos-adhoc.service";

/// What all of its versions put in their folder. Anything else in there is somebody's own.
const PARTS: [&str; 10] =
    ["bin", "components", "pages", "services", "packaging", "icons", "scripts", "shell.qml", "REVISION", "PACKAGED"];

/// Whether the original is what is installed in `folder`.
pub fn is_in(folder: &Path) -> bool {
    folder.join("shell.qml").exists()
}

/// The original while it is out of the way, and what is needed to put it back.
pub struct Aside {
    folder: PathBuf,
    moved: PathBuf,
    units: Vec<(PathBuf, String)>,
    launcher: Option<(PathBuf, String)>,
    /// Where its command points.
    command: Option<(PathBuf, PathBuf)>,
}

impl Aside {
    /// Closes its windows, stops its services and moves its folder.
    pub fn put(folder: &Path, command: &Path, launcher: &Path) -> Result<Aside, String> {
        let moved = folder.with_extension("original");
        if moved.exists() {
            return Err(format!("{} is in the way. Move it somewhere else first", moved.display()));
        }
        let units = folders::service().and_then(|file| Some(file.parent()?.to_path_buf()));
        let units = units.into_iter().flat_map(|dir| UNITS.map(|name| dir.join(name)));
        let read = |file: PathBuf| fs::read_to_string(&file).ok().map(|text| (file, text));
        let aside = Aside {
            folder: folder.to_path_buf(),
            moved,
            units: units.filter_map(read).collect(),
            launcher: read(launcher.to_path_buf()),
            command: fs::read_link(command).ok().map(|to| (command.to_path_buf(), to)),
        };
        // A window of it can do nothing without the rest.
        let mut close = Command::new("quickshell");
        let _ = close.arg("kill").arg("-p").arg(folder).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let _ = systemctl(&["stop", BY_WINDOW]);
        for name in UNITS {
            let _ = systemctl(&["disable", "--now", name]);
        }
        let removed = aside.units.iter().try_for_each(|(file, _)| at(file, fs::remove_file(file)));
        if let Err(reason) = removed.and_then(|()| at(folder, fs::rename(folder, &aside.moved))) {
            return Err(aside.back(&reason));
        }
        let _ = systemctl(&["daemon-reload"]);
        Ok(aside)
    }

    /// Puts it back after this one could not be installed, and says so with the reason.
    pub fn back(self, reason: &str) -> String {
        let put_back = || -> Result<(), String> {
            if self.moved.exists() {
                if self.folder.exists() {
                    at(&self.folder, fs::remove_dir_all(&self.folder))?;
                }
                at(&self.folder, fs::rename(&self.moved, &self.folder))?;
            }
            for (file, text) in self.units.iter().chain(&self.launcher) {
                at(file, fs::write(file, text))?;
            }
            if let Some((command, to)) = &self.command
                && fs::read_link(command).ok().as_ref() != Some(to)
            {
                let _ = fs::remove_file(command);
                at(command, std::os::unix::fs::symlink(to, command))?;
            }
            Ok(())
        };
        if let Err(failed) = put_back() {
            return format!("{reason}. The original Atmos could not be put back either: {failed}");
        }
        let _ = systemctl(&["daemon-reload"]);
        for (file, _) in self.units.iter().rev() {
            if let Some(name) = file.file_name().and_then(|name| name.to_str()) {
                let _ = systemctl(&["enable", "--now", name]);
            }
        }
        format!("{reason}. The original Atmos is still installed")
    }

    /// Removes it now that this one is in its place. What isn't its own stays in the folder.
    pub fn remove(self) -> Result<(), String> {
        for entry in at(&self.moved, fs::read_dir(&self.moved))?.flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            let kept = self.folder.join(&name);
            if !PARTS.iter().any(|part| name == *part) {
                if !kept.exists() {
                    at(&path, fs::rename(&path, &kept))?;
                }
            } else if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                at(&path, fs::remove_dir_all(&path))?;
            } else {
                at(&path, fs::remove_file(&path))?;
            }
        }
        let _ = fs::remove_dir(&self.moved); // only when empty
        // The copy of its source that it was built from, and the branch that it followed.
        if let Some(source) = folders::cache().map(|cache| cache.join("src"))
            && source.join(".git").exists()
            && is_in(&source)
        {
            at(&source, fs::remove_dir_all(&source))?;
        }
        let _ = folders::config().map(|config| fs::remove_file(config.join("atmos/channel")));
        Ok(())
    }
}

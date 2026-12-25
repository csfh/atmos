//! `atmos install` and `atmos uninstall`: both programs, the command, the launcher entry and the
//! login service ([`service`]), for this user only.
//!
//! It touches nothing it didn't put there, but for the original Atmos, whose place it takes ([`original`]). What
//! is its own is known by pointing at the installed program, so an earlier install is found under any name.

mod launcher;
mod places;
#[cfg(test)]
mod tests;

use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Stdio};
use std::{fs, io};

use crate::cli::original::Aside;
use crate::cli::service;
use crate::paths;
use launcher::desktop_entry;
use places::Places;

/// Says which path an error is about.
pub fn at<T>(path: &Path, result: io::Result<T>) -> Result<T, String> {
    result.map_err(|e| format!("{}: {e}", path.display()))
}

pub fn install(name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with('-') || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
    {
        return Err(format!("`{name}` can't be a command name: use letters, digits, - and _"));
    }
    let places = Places::find()?;
    let command = places.commands.join(name);
    let launcher = places.launchers.join(format!("{name}.desktop"));
    let installed_atmosd = places.programs.join("atmosd");
    service::unit(&installed_atmosd)?;

    // Everything that can refuse does so before anything changes.
    for (path, own) in [(&command, places.owns_command(&command)), (&launcher, places.owns_launcher(&launcher))] {
        if path.symlink_metadata().is_ok() && !own {
            return Err(format!(
                "{} belongs to something else, so nothing was installed. Remove it, or use another name: atmos install --as NAME",
                path.display(),
            ));
        }
    }
    let window = std::env::current_exe().map_err(|e| format!("can't find this program: {e}"))?;
    let atmosd = crate::paths::atmosd().ok_or("atmosd is missing. It belongs next to atmos")?;
    if !Command::new(&atmosd).arg("version").stdout(Stdio::null()).status().is_ok_and(|s| s.success()) {
        return Err(format!("{} doesn't run on this machine", atmosd.display()));
    }

    let Some(folder) = places.original() else { return put_in(name, &places, &window, &atmosd) };
    let (its_command, its_launcher) = (places.commands.join("atmos"), places.launchers.join("atmos.desktop"));
    let aside = Aside::put(folder, &its_command, &its_launcher)?;
    if let Err(reason) = put_in(name, &places, &window, &atmosd) {
        let _ = service::uninstall();
        for new in places.entries() {
            let _ = fs::remove_file(new);
        }
        // It doesn't stay installed without its service, as it does where there was no original.
        return Err(aside.back(reason.trim_start_matches(NO_SERVICE).to_string()));
    }
    say!("It has taken the place of the original Atmos. The settings you changed there stay.");
    aside.remove().map_err(|e| format!("Atmos is installed, but some of the original is left: {e}"))
}

const NO_SERVICE: &str = "Atmos is installed, but its service is not: ";

/// Installs the two programs in their place, and what points at them.
fn put_in(name: &str, places: &Places, window: &Path, atmosd: &Path) -> Result<(), String> {
    let command = places.commands.join(name);
    let launcher = places.launchers.join(format!("{name}.desktop"));
    let installed_atmosd = places.programs.join("atmosd");
    for dir in [&places.programs, &places.commands, &places.launchers] {
        at(dir, fs::create_dir_all(dir))?;
    }
    put(window, &places.atmos)?;
    put(atmosd, &installed_atmosd)?;
    for old in places.entries() {
        at(&old, fs::remove_file(&old))?;
    }
    at(&command, symlink(&places.atmos, &command))?;
    at(&launcher, fs::write(&launcher, desktop_entry(name, &places.atmos)))?;
    say!("Installed as `{name}` in {}.", places.programs.display());
    if !std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir == places.commands)) {
        say!("{} is not on your PATH, so the shell won't find `{name}` yet.", places.commands.display());
    }

    // What an older Atmos wrote. Without it everything else works all the same.
    let mended = Command::new(&installed_atmosd).arg("mend").output();
    let said = |words: &[u8]| String::from_utf8_lossy(words).trim().to_string();
    match mended {
        Ok(out) if !out.status.success() => say!("Your settings file couldn't be updated: {}", said(&out.stderr)),
        Ok(out) if !out.stdout.is_empty() => say!("{}", said(&out.stdout)),
        Ok(_) => {}
        Err(e) => say!("Your settings file couldn't be updated: {e}"),
    }

    service::install(&installed_atmosd).map_err(|e| format!("{NO_SERVICE}{e}"))
}

/// Installs the newest release over this one, with the script that also installs the first.
pub fn update() -> Result<(), String> {
    let places = Places::own()?;
    let command = places.entries().into_iter().find(|path| path.parent() == Some(&places.commands));
    let name = command.as_deref().and_then(Path::file_name).and_then(|name| name.to_str());
    let name = name.ok_or("Atmos is not installed, so there is nothing to update. Run `atmos install` first")?;
    let script = Command::new("sh")
        .args(["-c", include_str!("../../../install.sh")])
        .env("ATMOS_HAVE", env!("CARGO_PKG_VERSION"))
        .env("ATMOS_NAME", name)
        .status();
    match script {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("nothing was updated".into()),
        Err(e) => Err(format!("sh: {e}")),
    }
}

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
    let kept = paths::state().map(|dir| dir.display().to_string()).unwrap_or_default();
    say!("Your settings are kept, and the history in {kept}.");
    Ok(())
}

/// Puts a program in place whole, so one that is running keeps its file.
fn put(from: &Path, to: &Path) -> Result<(), String> {
    if from.canonicalize().ok() == to.canonicalize().ok() {
        return Ok(()); // the installed copy, repairing itself
    }
    let new = to.with_extension("new");
    at(&new, fs::copy(from, &new))?;
    at(to, fs::rename(&new, to))
}

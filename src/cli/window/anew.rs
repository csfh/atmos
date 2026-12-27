//! Starting again, as after an update.

use std::io::Error;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::Hub;
use crate::state::NEW;

/// Becomes the program that is now in the place of this one, or this one again, and opens its window on a page. It
/// returns only if that fails, with why.
pub(super) fn become_new(page: Hub, args: &[String]) -> Error {
    // Where another was put there, this is what the system calls the old one.
    let named = std::env::current_exe().map(|own| own.display().to_string()).unwrap_or_default();
    let place = Path::new(named.strip_suffix(" (deleted)").unwrap_or(&named));
    // One that was removed can still be started by what runs.
    let program = if place.is_file() { place } else { Path::new("/proc/self/exe") };
    let mut command = Command::new(program);
    command.arg(page.slug());
    // One of two on purpose stays that.
    if args.iter().any(|arg| arg == NEW) {
        command.arg(NEW);
    }
    // It was for the first start.
    command.env_remove("XDG_ACTIVATION_TOKEN").exec()
}

//! `atmos`, and `atmos sound`: opening the window. The window itself talks to atmosd and to nothing else, so what has to
//! be there before it is seen to here, and so is what comes after it.

pub mod single;

use std::io::Error;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::state::NEW;
use crate::{Hub, window};
use single::Start;

/// Opens the window for what is in `args`, unless there is one that can be shown instead, and returns once it was
/// closed.
pub fn open(args: &[String]) -> Result<(), String> {
    let start = single::start(args);
    if matches!(start, Start::Shown) {
        return Ok(());
    }
    // Without atmosd the window says so, and goes on as soon as there is one.
    if let Err(why) = super::service::wake() {
        eprintln!("atmos: {why}");
    }
    let anew = window::open(|window| {
        let Start::First(listener) = start else { return };
        listener.serve(move |asked, done| {
            window.update(move |s, _| {
                s.goal = asked.goal;
                done();
            });
            window.activate(asked.token);
            // A token can be from long ago, as in a terminal that was started with one. This asks without.
            window.focus();
        });
    });
    match anew.map_err(|error| unopened(&error))? {
        Some(page) => Err(format!("can't start anew: {}", become_new(page, args))),
        None => Ok(()),
    }
}

/// Becomes the program that is now in the place of this one, or this one again, and opens its window on a page. It
/// returns only if that fails, with why.
fn become_new(page: Hub, args: &[String]) -> Error {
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

/// Why there is no window, for who asked for one in a terminal. Mostly that is over SSH.
fn unopened(error: &str) -> String {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let wayland = set("WAYLAND_DISPLAY").is_some_and(|name| {
        // Its name may be a path, which then replaces the folder.
        let folder = set("XDG_RUNTIME_DIR").unwrap_or_default();
        UnixStream::connect(Path::new(&folder).join(name)).is_ok()
    });
    if wayland || set("WAYLAND_SOCKET").is_some() || set("DISPLAY").is_some() {
        // Before that it says where in the code it was noticed.
        let why = error.rsplit(": ").next().unwrap_or(error);
        return format!("the window can't be opened: {why}");
    }
    "the window can't be opened, as this terminal has no desktop to open it on.\n\n\
     `atmos get` prints live readings, and `atmos help` lists what else works in a terminal."
        .into()
}

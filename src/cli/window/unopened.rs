//! Why there is no window.

use std::os::unix::net::UnixStream;
use std::path::Path;

/// Tells it to who asked for one in a terminal. Mostly that is over SSH.
pub(super) fn unopened(error: &str) -> String {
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

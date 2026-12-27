//! One window is enough: who runs `atmos sound` while it is open, or presses its entry in the launcher once more,
//! gets that one, on the page that was asked for.

use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use serde_json::json;

use super::{Asked, Listener};
use crate::cli::Atmosd;
use crate::paths;
use crate::state::Goal;

/// How long atmosd has to say something. A window doesn't wait for one that hangs.
pub(super) const PATIENCE: Duration = Duration::from_secs(1);

pub enum Start {
    /// The window that the next ones ask for.
    First(Listener),
    /// A window that nobody asks for, as it is another on purpose.
    Beside,
    /// The open window has what was asked for.
    Shown,
}

/// Which windows go together: those on this desktop and of the same build. An older one that is still open after an
/// update would show old pages, and may not get on with atmosd.
fn own() -> Option<String> {
    let program = std::fs::metadata("/proc/self/exe").ok()?;
    let desktop = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    Some(format!("{:x}-{:x} {desktop}", program.dev(), program.ino()))
}

/// Has the open window do what is in `args`, or becomes the one that is open.
pub fn start(args: &[String]) -> Start {
    // With Rune's own flags it draws a picture, or is looked into.
    if args.iter().any(|arg| arg.starts_with('-')) {
        return Start::Beside;
    }
    let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
    match (paths::socket(), own()) {
        (Some(socket), Some(own)) => meet(&socket, &own, &Asked { goal: Goal::asked_for(args), token }),
        _ => Start::Beside,
    }
}

/// Asks the atmosd at this socket, which knows of the open windows. Without one there is none to show.
pub fn meet(socket: &Path, own: &str, asked: &Asked) -> Start {
    let mut atmosd = Atmosd::at(socket, PATIENCE);
    if atmosd.as_mut().is_some_and(|atmosd| take_place(atmosd, own, Some(asked))) {
        return Start::Shown;
    }
    Start::First(Listener { socket: socket.into(), own: own.into(), atmosd })
}

/// Takes the place of the open window, unless that comes for what is asked. Says whether it does.
pub(super) fn take_place(atmosd: &mut Atmosd, own: &str, asked: Option<&Asked>) -> bool {
    let answer = atmosd.ask(json!({"op": "window.open", "key": own, "value": asked.map(Asked::write)}));
    answer.is_ok_and(|answer| answer["shown"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::NEW;

    #[test]
    fn flags_are_for_another_window() {
        assert!(matches!(start(&["sound".into(), NEW.into()]), Start::Beside));
    }
}

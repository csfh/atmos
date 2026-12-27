//! One window is enough: who runs `atmos sound` while it is open, or presses its entry in the launcher once more,
//! gets that one, on the page that was asked for.

use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::cli::Atmosd;
use crate::metrics::wire;
use crate::state::Call;
use crate::{Hub, paths};

/// Opens another window all the same.
pub const NEW: &str = "--new-window";

/// Opens the window at its search, for the words after it.
pub const SEARCH: &str = "search";

/// How long atmosd has to say something. A window doesn't wait for one that hangs.
const PATIENCE: Duration = Duration::from_secs(1);

/// How long until an atmosd that is gone is looked for again.
const AGAIN: Duration = Duration::from_secs(2);

/// What another start of Atmos asks the open window for.
#[derive(Clone, PartialEq, Debug)]
pub struct Asked {
    /// None leaves it as it is.
    pub call: Option<Call>,
    /// What lets the window come to the front, if whoever started Atmos gave it that.
    pub token: String,
}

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
        (Some(socket), Some(own)) => meet(&socket, &own, &Asked { call: call(args), token }),
        _ => Start::Beside,
    }
}

/// Asks the atmosd at this socket, which knows of the open windows. Without one there is none to show.
pub fn meet(socket: &Path, own: &str, asked: &Asked) -> Start {
    let mut atmosd = Atmosd::at(socket, PATIENCE);
    if atmosd.as_mut().is_some_and(|atmosd| open(atmosd, own, Some(asked))) {
        return Start::Shown;
    }
    Start::First(Listener { socket: socket.into(), own: own.into(), atmosd })
}

/// Takes the place of the open window, unless that comes for what is asked. Says whether it does.
fn open(atmosd: &mut Atmosd, own: &str, asked: Option<&Asked>) -> bool {
    let answer = atmosd.ask(json!({"op": "window.open", "key": own, "value": asked.map(Asked::write)}));
    answer.is_ok_and(|answer| answer["shown"] == true)
}

/// The page that is named in the arguments, or what is to be searched for.
pub fn call(args: &[String]) -> Option<Call> {
    let mut words = args.iter().map(String::as_str).filter(|arg| *arg != NEW);
    match words.next()? {
        // On one line, as it is handed on.
        SEARCH => Some(Call::Search(words.flat_map(str::split_whitespace).collect::<Vec<_>>().join(" "))),
        first => Hub::from_slug(first).or_else(|| words.find_map(Hub::from_slug)).map(Call::Page),
    }
}

impl Asked {
    fn write(&self) -> Json {
        json!({"call": self.call.as_ref().map(Call::write), "token": self.token})
    }

    fn read(sent: &Json) -> Asked {
        let text = |name: &str| sent[name].as_str().unwrap_or_default();
        Asked { call: Call::read(text("call")), token: text("token").into() }
    }
}

impl Call {
    fn write(&self) -> String {
        match self {
            Call::Page(hub) => hub.slug().into(),
            Call::Search(words) => format!("{SEARCH} {words}"),
        }
    }

    fn read(line: &str) -> Option<Call> {
        match line.strip_prefix(SEARCH).and_then(|rest| rest.strip_prefix(' ')) {
            Some(words) => Some(Call::Search(words.into())),
            None => Hub::from_slug(line).map(Call::Page),
        }
    }
}

/// The program that was put in the place of this one, as an install does.
pub fn replaced() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let place = PathBuf::from(program.to_str()?.strip_suffix(" (deleted)")?);
    place.is_file().then_some(place)
}

/// Starts Atmos anew in place of this one, on a page: the program that was put in its place, if there is one. It
/// returns only if that fails, and says why.
pub fn reopen(hub: Hub) -> String {
    let program = match replaced().map_or_else(std::env::current_exe, Ok) {
        Ok(program) => program,
        Err(e) => return e.to_string(),
    };
    let mut command = Command::new(program);
    command.arg(hub.slug());
    // One of two on purpose stays that.
    if std::env::args().any(|arg| arg == NEW) {
        command.arg(NEW);
    }
    // It was for the first start.
    command.env_remove("XDG_ACTIVATION_TOKEN").exec().to_string()
}

/// What the open window hears atmosd with when it is asked for.
pub struct Listener {
    socket: PathBuf,
    own: String,
    atmosd: Option<Atmosd>,
}

impl Listener {
    /// Hands on what it is asked for, with what says that it was done.
    pub fn serve(mut self, does: impl Fn(Asked, Box<dyn FnOnce() + Send>) + Send + 'static) {
        std::thread::spawn(move || {
            loop {
                if let Some(atmosd) = &mut self.atmosd {
                    hear(atmosd, &does);
                }
                std::thread::sleep(AGAIN);
                self.atmosd = Atmosd::at(&self.socket, PATIENCE);
                if let Some(atmosd) = &mut self.atmosd {
                    open(atmosd, &self.own, None);
                }
            }
        });
    }
}

/// Listens until atmosd ends or hangs, which otherwise says every few seconds that it is well.
fn hear(atmosd: &mut Atmosd, does: &impl Fn(Asked, Box<dyn FnOnce() + Send>)) {
    while let Ok(sent) = atmosd.hear() {
        if sent["event"] != "called" {
            continue;
        }
        let (called, back) = (&sent["result"], atmosd.answers());
        let came = json!({"id": 1, "op": "window.came", "key": called["call"]});
        let done = move || {
            if let Ok(back) = back {
                let _ = wire::write(back, &came);
            }
        };
        does(Asked::read(&called["wanted"]), Box::new(done));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_arrives() {
        let search = |words: &str| Some(Call::Search(words.into()));
        for call in [Some(Call::Page(Hub::Sound)), None, search(""), search("night light")] {
            let asked = Asked { call, token: "a token".into() };
            assert_eq!(Asked::read(&asked.write()), asked);
        }
    }

    #[test]
    fn flags_are_for_another_window() {
        let args = |all: &[&str]| all.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        assert!(matches!(start(&args(&["sound", NEW])), Start::Beside));
        for all in [&[NEW, "sound"], &["sound", NEW]] {
            assert_eq!(call(&args(all)), Some(Call::Page(Hub::Sound)));
        }
        let search = |words: &str| Some(Call::Search(words.into()));
        assert_eq!(call(&args(&["search", "sound", NEW])), search("sound"), "a page is searched for, too");
        assert_eq!(call(&args(&["search", " night\n light"])), search("night light"));
        assert_eq!((call(&args(&["search"])), call(&[])), (search(""), None));
    }
}

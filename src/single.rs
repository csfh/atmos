//! One window is enough: who runs `atmos sound` while it is open, or presses its entry in the launcher once more,
//! gets that one, on the page that was asked for.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use rustix::net::sockopt::socket_peercred;
use rustix::process::getuid;

use crate::Hub;
use crate::state::Call;

/// Opens another window all the same.
pub const NEW: &str = "--new-window";

/// Opens the window at its search, for the words after it.
pub const SEARCH: &str = "search";

/// How long the open window has to answer. One that hangs is of no use to anybody.
const PATIENCE: Duration = Duration::from_secs(2);

/// What another start of Atmos asks the open window for.
#[derive(Clone, PartialEq, Debug)]
pub struct Asked {
    /// None leaves it as it is.
    pub call: Option<Call>,
    /// What lets the window come to the front, if whoever started Atmos gave it that.
    pub token: String,
}

pub enum Start {
    /// The window that the next ones ask.
    First(Listener),
    /// A window that nobody asks, as there is another or no way to be asked.
    Beside,
    /// The open window has what was asked for.
    Shown,
}

pub struct Listener(UnixListener);

/// What the window is known by to others of this user, on this desktop and from the same build: an older one that
/// is still open after an update would show old pages, and may not get on with atmosd. There is no file for it
/// that could be left behind.
fn name() -> Option<String> {
    let program = std::fs::metadata("/proc/self/exe").ok()?;
    let mut hash = DefaultHasher::new();
    (getuid().as_raw(), program.dev(), program.ino()).hash(&mut hash);
    ["XDG_RUNTIME_DIR", "WAYLAND_DISPLAY"].map(std::env::var_os).hash(&mut hash);
    Some(format!("{}/window/{:016x}", crate::APP_ID, hash.finish()))
}

/// Asks the open window for what is in `args`, or becomes the one to ask.
pub fn start(args: &[String]) -> Start {
    // With Rune's own flags it draws a picture, or is looked into.
    if args.iter().any(|arg| arg.starts_with('-')) {
        return Start::Beside;
    }
    let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
    name().map_or(Start::Beside, |name| meet(&name, &Asked { call: call(args), token }))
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

/// Becomes the program that was put in the place of this one, on a page. It returns only if that fails, and says why.
pub fn reopen(hub: Hub) -> String {
    let Some(program) = replaced() else { return "the new version was not found".into() };
    let mut command = Command::new(program);
    command.arg(hub.slug());
    // One of two on purpose stays that.
    if std::env::args().any(|arg| arg == NEW) {
        command.arg(NEW);
    }
    // It was for the first start.
    command.env_remove("XDG_ACTIVATION_TOKEN").exec().to_string()
}

fn meet(name: &str, asked: &Asked) -> Start {
    let Ok(at) = SocketAddr::from_abstract_name(name) else { return Start::Beside };
    match UnixListener::bind_addr(&at) {
        Ok(listener) => Start::First(Listener(listener)),
        Err(e) if e.kind() == ErrorKind::AddrInUse && ask(&at, asked).is_ok() => Start::Shown,
        Err(_) => Start::Beside,
    }
}

/// Any user can take a name or call it.
fn is_own(stream: &UnixStream) -> bool {
    socket_peercred(stream).is_ok_and(|peer| peer.uid == getuid())
}

fn ask(at: &SocketAddr, asked: &Asked) -> std::io::Result<()> {
    let mut stream = UnixStream::connect_addr(at)?;
    if !is_own(&stream) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    write!(stream, "{}\n{}", asked.call.as_ref().map(Call::write).unwrap_or_default(), asked.token)?;
    stream.shutdown(Shutdown::Write)?;
    stream.read_exact(&mut [0])
}

impl Listener {
    /// Hands on what it is asked for, with what says that it was done.
    pub fn serve(self, does: impl Fn(Asked, Box<dyn FnOnce() + Send>) + Send + 'static) {
        std::thread::spawn(move || {
            for mut stream in self.0.incoming().flatten().filter(is_own) {
                let mut said = String::new();
                let _ = stream.set_read_timeout(Some(PATIENCE));
                if (&stream).take(4096).read_to_string(&mut said).is_err() {
                    continue;
                }
                let (call, token) = said.split_once('\n').unwrap_or_default();
                let asked = Asked { call: Call::read(call), token: token.into() };
                does(asked, Box::new(move || _ = stream.write_all(b"1")));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn the_second_window_is_the_first() {
        let name = format!("atmos-test/{}", std::process::id());
        let asked = |call: &Option<Call>| Asked { call: call.clone(), token: "a token".into() };
        let search = |words: &str| Some(Call::Search(words.into()));
        let hangs = Some(Call::Page(Hub::Power));
        let Start::First(listener) = meet(&name, &asked(&None)) else { panic!("it is the first") };
        let (tell, told) = channel();
        listener.serve(move |asked, done| {
            // One that hangs says nothing.
            if asked.call != Some(Call::Page(Hub::Power)) {
                done();
            }
            tell.send(asked).unwrap();
        });
        for call in [Some(Call::Page(Hub::Sound)), None, search(""), search("night light")] {
            assert!(matches!(meet(&name, &asked(&call)), Start::Shown));
            assert_eq!(told.recv().unwrap(), asked(&call));
        }
        assert!(matches!(meet(&name, &asked(&hangs)), Start::Beside), "it opens its own window then");
        assert!(matches!(meet(&format!("{name} 2"), &asked(&None)), Start::First(_)), "another desktop or build");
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

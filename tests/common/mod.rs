//! What the tests that run the real programs share.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

pub fn package(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The atmosd that `just build` makes.
pub fn atmosd() -> PathBuf {
    let bin = package("bin/atmosd");
    assert!(bin.is_file(), "bin/atmosd is missing: run `just build`");
    bin
}

/// What atmosd's own tests read.
pub fn testdata(name: &str) -> PathBuf {
    package("backend/internal/metrics/testdata").join(name)
}

/// Puts a made-up machine together in a `root` of its own.
pub fn make_up(root: &Path, parts: &[&str]) {
    std::fs::create_dir(root).unwrap();
    for part in parts {
        let from = testdata(part).join(".");
        assert!(Command::new("cp").arg("-a").arg(from).arg(root).status().unwrap().success());
    }
}

/// An atmosd that ends with its test.
pub struct Running(Child);

impl Running {
    /// The one of a made-up machine, once it answers.
    pub fn on(root: &Path, socket: &Path, state: &Path, flags: &[&str]) -> Running {
        let mut command = Command::new(atmosd());
        command.args(flags).arg("--root").arg(root).arg("--socket").arg(socket).arg("--state").arg(state);
        let running = Running(command.arg("daemon").spawn().unwrap());
        until_it_answers(socket);
        running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn until_it_answers(socket: &Path) {
    until("atmosd", || UnixStream::connect(socket).is_ok());
}

pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    found(what, || done().then_some(()));
}

/// Looks for something until it is there. This is far longer than anything takes that works.
pub fn found<T>(what: &str, look: impl FnMut() -> Option<T>) -> T {
    found_within(Duration::from_secs(12), what, look)
}

pub fn found_within<T>(time: Duration, what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + time;
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < deadline, "still no {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

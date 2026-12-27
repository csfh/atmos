//! What the window has of the real bin/atmosd, which `just build` makes. Each test has its own socket, so none can
//! reach an atmosd that is in use.

mod charts;
#[path = "../common/mod.rs"]
mod common;
mod fitting;
mod fonts;
mod leaving;
mod pictures;
mod readings;
mod windows;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use atmos::Hub;
use atmos::feed::{Feed, Item, Lost};
use common::{Running, atmosd, found, found_within, make_up, until};

/// A directory of the test's own. At the end it is removed, and any atmosd on its socket stopped.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("atmos-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("s")
    }

    /// The atmosd of a made-up machine on this test's socket, which ends when this is dropped.
    fn made_up(&self) -> Running {
        let root = self.0.join("root");
        if !root.exists() {
            make_up(&root, &["before"]);
        }
        Running::on(&root, &self.socket(), &self.0.join("state"), &[])
    }

    /// The atmosd on this test's socket, and no other.
    fn pid(&self) -> Option<u32> {
        let pattern = format!("--socket {} daemon", self.socket().display());
        let out = Command::new("pgrep").args(["-f", "--", &pattern]).output().unwrap();
        String::from_utf8(out.stdout).unwrap().lines().next()?.parse().ok()
    }

    fn signal(&self, signal: &str) {
        let pid = self.pid().expect("no atmosd");
        assert!(Command::new("kill").args([signal, &pid.to_string()]).status().unwrap().success());
    }

    /// Starts this atmosd on the socket of the test, once one from before has ended.
    fn start(&self, atmosd: &Path) {
        until("end of the last one", || self.pid().is_none());
        let mut command = Command::new(atmosd);
        command.arg("--state").arg(self.0.join("state")).arg("--socket").arg(self.socket()).arg("daemon");
        let mut child = command.spawn().unwrap();
        std::thread::spawn(move || child.wait());
    }

    /// What a window on this page has of whoever is at the socket of the test, and how often it was woken.
    fn feed(&self, page: Hub) -> (Feed, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let mut feed = Feed::default();
        feed.connect_to(Some(self.socket()), Arc::new(move || _ = count.fetch_add(1, Ordering::Relaxed)));
        feed.show(page);
        (feed, wakes)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        if let Some(pid) = self.pid() {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An item of the open page, once it is like this and atmosd is there.
fn item(feed: &mut Feed, key: &str, done: impl Fn(&Item) -> bool) -> Rc<Item> {
    found(&format!("such {key}"), || {
        feed.receive();
        let item = feed.page().and_then(|page| page.item(key));
        item.filter(|item| feed.heard() && !item.reading && done(item)).cloned()
    })
}

/// Whether a switch of the open page is on, once atmosd has read it.
fn switch(feed: &mut Feed, key: &str, on: bool) -> Rc<Item> {
    item(feed, key, |item| item.switch.as_ref().is_some_and(|switch| switch.on == on))
}

/// Why there is no atmosd, once that is known.
fn why_lost(feed: &mut Feed) -> Lost {
    found("sign that atmosd is missed", || {
        feed.receive();
        feed.lost().cloned()
    })
}

/// Has atmosd answer again after it was lost, and says so if that takes longer than this.
fn find_again(feed: &mut Feed, time: Duration) {
    found_within(time, "atmosd", || {
        feed.receive();
        feed.lost().is_none().then_some(())
    });
}

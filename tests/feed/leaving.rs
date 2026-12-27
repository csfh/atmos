//! An atmosd that goes, and one that comes back.

use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use atmos::Hub;
use atmos::feed::{Lost, Work};
use atmos_protocol::view::Call;

use super::fitting::{hello, only_send, sent};
use super::{Dir, atmosd, find_again, item, until, why_lost};

/// What is changed without atmosd fails at once, in words that say so by themselves.
#[test]
fn a_change_without_atmosd_fails() {
    let dir = Dir::new("alone");
    let (mut feed, _) = dir.feed(Hub::Sound);
    assert_eq!(why_lost(&mut feed), Lost::Absent);
    assert!(feed.page().is_none(), "nothing was ever read");
    feed.run(&Call::set("audio.muted", true));
    let failed = Work::Failed("The Atmos service was not connected.".into(), None);
    assert_eq!(feed.work("audio.muted"), Some(&failed));
}

/// The window says when atmosd dies, and goes on once it is back. atmosd stays when its window is let go.
#[test]
fn atmosd_outlives_the_window() {
    let dir = Dir::new("life");
    dir.start(&atmosd());
    let (mut feed, _) = dir.feed(Hub::Monitor);
    let threads = item(&mut feed, "draw threads", |_| true);

    dir.signal("-KILL");
    assert_eq!(why_lost(&mut feed), Lost::Stopped);
    let left = feed.page().unwrap().item("draw threads").unwrap();
    assert!(!left.reading && left.key == threads.key, "what was read is still there");
    dir.start(&atmosd());
    item(&mut feed, "draw threads", |_| true);
    assert_eq!(feed.lost(), None);

    let pid = dir.pid();
    drop(feed);
    std::thread::sleep(Duration::from_millis(500));
    assert!(pid.is_some() && dir.pid() == pid, "atmosd left with its window");
}

/// A build that takes atmosd's place on disk takes over, with or without a window.
#[test]
fn a_new_build_takes_over() {
    let dir = Dir::new("build");
    let bin = dir.0.join("atmosd");
    let install = || {
        std::fs::copy(atmosd(), dir.0.join("next")).unwrap();
        std::fs::rename(dir.0.join("next"), &bin).unwrap();
    };
    install();
    dir.start(&bin);
    let (mut feed, _) = dir.feed(Hub::Monitor);
    item(&mut feed, "draw threads", |_| true);
    let runs = || std::fs::read_link(format!("/proc/{}/exe", dir.pid().unwrap_or_default())).unwrap_or_default();
    assert_eq!(runs(), bin);
    install();
    assert_ne!(runs(), bin, "the old build should run from a deleted file");
    until("new build", || {
        feed.receive();
        runs() == bin
    });
    feed.show(Hub::Power);
    item(&mut feed, "power.lock", |_| true);
}

/// The system still connects to an atmosd that hangs. That doesn't make it one that answers, and it is
/// sent no change, which it would make whenever it goes on.
#[test]
fn an_atmosd_that_hangs_stays_lost() {
    let dir = Dir::new("hangs");
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, _) = dir.feed(Hub::Monitor);
    assert_eq!(why_lost(&mut feed), Lost::Hangs);
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        feed.receive();
        assert!(feed.lost().is_some(), "it counts as back");
        std::thread::sleep(Duration::from_millis(5));
    }
    feed.run(&Call::set("history.collecting", false));
    assert!(matches!(feed.work("history.collecting"), Some(Work::Failed(..))));
    // It goes on.
    only_send(server, sent(&[hello()]));
    find_again(&mut feed, Duration::from_secs(2));
}

/// It starts again when it is asked to, as the same process, and nobody is told that it was gone.
#[test]
fn a_window_can_have_atmosd_restart() {
    let dir = Dir::new("again");
    dir.start(&atmosd());
    let (mut feed, _) = dir.feed(Hub::Monitor);
    item(&mut feed, "draw memory", |_| true);
    let pid = dir.pid();
    feed.restart();
    assert!(feed.restarting());
    until("restarted atmosd", || {
        feed.receive();
        assert_eq!(feed.lost(), None);
        !feed.restarting()
    });
    item(&mut feed, "draw memory", |_| true);
    assert!(pid.is_some() && dir.pid() == pid);
}

/// An atmosd that comes back by itself, as after an update, is found at once, not with the next try. That
/// also holds right after the window was opened.
#[test]
fn an_atmosd_that_another_starts_is_found_soon() {
    let dir = Dir::new("back");
    let (mut feed, _) = dir.feed(Hub::Monitor);
    for wait in [2500, 700] {
        // Past the first try, which waits for one that was just started.
        std::thread::sleep(Duration::from_millis(wait));
        feed.receive();
        assert!(feed.lost().is_some());
        let atmosd = dir.made_up();
        find_again(&mut feed, Duration::from_secs(1));
        item(&mut feed, "draw memory", |_| true);
        drop(atmosd);
    }
}

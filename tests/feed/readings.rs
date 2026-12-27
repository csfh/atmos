//! What atmosd reads of a machine, as the window has it.

use std::sync::atomic::Ordering;
use std::time::Duration;

use atmos::Hub;
use atmos::feed::{Drawn, Item};

use super::common::testdata;
use super::{Dir, atmosd, item, switch};

/// How busy each thread is, in words.
fn threads(item: &Item) -> Vec<(i64, String)> {
    let Drawn::Threads(busy) = &item.drawn else { panic!("{:?} is another drawing", item.key) };
    busy.threads.iter().map(|thread| (thread.number, thread.says.clone())).collect()
}

/// The Go fixtures, read by atmosd and received here, are what the Go tests expect.
#[test]
fn a_known_machine_is_shown_as_it_is() {
    let dir = Dir::new("known");
    let _atmosd = dir.made_up();
    let (mut feed, wakes) = dir.feed(Hub::Monitor);
    assert!(feed.page().is_none());

    // Counters that stand still have no answer, and none is made up.
    let still = item(&mut feed, "draw threads", |_| true);
    assert!(threads(&still).is_empty(), "{:?}", threads(&still));
    std::fs::copy(testdata("after/proc/stat"), dir.0.join("next")).unwrap();
    std::fs::rename(dir.0.join("next"), dir.0.join("root/proc/stat")).unwrap();
    let busy = threads(&item(&mut feed, "draw threads", |item| !threads(item).is_empty()));
    let busy: Vec<_> = busy.iter().map(|(number, says)| (*number, says.as_str())).collect();
    assert_eq!(busy, [(0, "0%"), (1, "25%"), (2, "55%"), (10, "100%")]);
    assert!(wakes.load(Ordering::Relaxed) > 0);

    // Other kinds, on other pages.
    feed.show(Hub::Bluetooth);
    switch(&mut feed, "bluetooth.powered", true);
    let devices = item(&mut feed, "list bluetooth.devices", |_| true);
    assert_eq!(devices.rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>(), ["Headset", "Keyboard"]);
    feed.show(Hub::Power);
    let profile = item(&mut feed, "power.profile", |_| true);
    assert_eq!(profile.pick.as_ref().unwrap().now, "power-saver");
    feed.show(Hub::Sound);
    let volume = item(&mut feed, "audio.volume", |_| true);
    assert_eq!(volume.slide.as_ref().unwrap().value, Some(125.0));
}

/// For a window that nobody sees, which takes no news, atmosd stops reading. It goes on as the window is back, and
/// what was read before is there until then.
#[test]
fn nothing_is_read_for_a_window_that_is_not_seen() {
    let dir = Dir::new("unseen");
    dir.start(&atmosd());
    let (mut feed, wakes) = dir.feed(Hub::Monitor);
    item(&mut feed, "draw threads", |item| !threads(item).is_empty());
    // As long as it is taken, it goes on.
    let count = |secs: f32| {
        let before = wakes.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs_f32(secs));
        wakes.load(Ordering::Relaxed) - before
    };
    assert!(count(2.5) >= 1);
    feed.receive();
    count(13.0);
    assert_eq!(count(3.5), 0, "it is still read");
    assert_eq!(feed.lost(), None);

    feed.receive();
    assert!(feed.page().unwrap().item("draw threads").is_some_and(|item| !item.reading));
    assert!(count(2.5) >= 1);
}

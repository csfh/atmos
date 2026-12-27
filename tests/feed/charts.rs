//! What atmosd has recorded, which it draws the charts of.

use atmos::Hub;
use atmos::feed::Feed;
use atmos_protocol::view::Call;

use super::{Dir, found, item, switch, until};

const COLLECTING: &str = "history.collecting";

/// Has the window have a chart that starts then.
fn since(feed: &mut Feed, from: &str) {
    found(&format!("chart since {from}"), || {
        feed.receive();
        (feed.chart("cpu.usage")?.ago == from).then_some(())
    });
}

/// Collecting is on until it is paused, stays paused over a restart, and never stops live readings.
#[test]
fn collecting_can_be_paused() {
    let dir = Dir::new("pause");
    let running = dir.made_up();
    let (mut one, _) = dir.feed(Hub::Monitor);
    let on = switch(&mut one, COLLECTING, true);
    one.run(&on.switch.as_ref().unwrap().turns);
    switch(&mut one, COLLECTING, false);
    dir.signal("-TERM");
    until("end of the first", || dir.pid().is_none());
    drop((one, running));
    let _running = dir.made_up();
    let (mut two, _) = dir.feed(Hub::Monitor);
    let off = switch(&mut two, COLLECTING, false);
    item(&mut two, "draw threads", |_| true);
    two.run(&off.switch.as_ref().unwrap().turns);
    switch(&mut two, COLLECTING, true);
    assert!(dir.0.join("state/history.db").is_file());
}

/// The charts go as far back as was chosen, all of them at the same time.
#[test]
fn charts_go_back_as_far_as_is_chosen() {
    let dir = Dir::new("spans");
    let _running = dir.made_up();
    let (mut feed, _) = dir.feed(Hub::Monitor);
    since(&mut feed, "24 hours ago");
    feed.run(&Call::set("atmos.chart_span", "hour"));
    since(&mut feed, "An hour ago");
    assert_eq!(feed.chart("system.load").unwrap().ago, "An hour ago");
}

/// A history that can't be opened is explained, and live readings go on without it.
#[test]
fn a_broken_history_is_explained() {
    let dir = Dir::new("unreadable");
    std::fs::create_dir_all(dir.0.join("state")).unwrap();
    let file = dir.0.join("state/history.db");
    std::fs::write(&file, "this is not a database, however long it goes on").unwrap();
    let _running = dir.made_up();
    let (mut feed, _) = dir.feed(Hub::Monitor);
    let said = item(&mut feed, COLLECTING, |_| true).hint.clone();
    assert!(said.contains("can't be opened") && said.contains("history.db"), "{said}");
    item(&mut feed, "draw threads", |_| true);
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("this is not"), "the file was replaced");
}

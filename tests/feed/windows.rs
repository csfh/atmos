//! Windows with the real atmosd: the first one, the next one, and what it finds.

use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use atmos::cli::window::Asked;
use atmos::cli::window::single::{Start, meet};
use atmos::state::Goal;
use atmos::{AppState, Hub};
use atmos_protocol::view::Call;
use rune::{Env, Runtime};
use serde_json::json;

use super::common::until_it_answers;
use super::fitting::{hello, only_send, sent};
use super::{Dir, atmosd, item, until};

fn shown(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, atmos::view, (1040.0, 700.0), Env::new(true, 1.0));
    rt.poll = Some(atmos::live::poll);
    rt
}

fn wait(rt: &mut Runtime<AppState>, what: &str, done: &dyn Fn(&AppState) -> bool) {
    until(what, || {
        rt.frame(0.016);
        done(&rt.state)
    });
}

/// Another start of Atmos has the open window do what it is for. That goes through atmosd, and on after that was
/// away.
#[test]
fn the_second_window_is_the_first() {
    let dir = Dir::new("windows");
    let asked = |hub: Hub| Asked { goal: Some(Goal::Page(hub)), token: "a token".into() };
    assert!(matches!(meet(&dir.socket(), "here", &asked(Hub::Home)), Start::First(_)), "without an atmosd");
    dir.start(&atmosd());
    until_it_answers(&dir.socket());
    let Start::First(listener) = meet(&dir.socket(), "here", &asked(Hub::Home)) else { panic!("it is the first") };
    let (tell, told) = std::sync::mpsc::channel();
    listener.serve(move |asked, done| {
        // One that hangs says nothing.
        if asked.goal != Some(Goal::Page(Hub::Power)) {
            done();
        }
        tell.send(asked).unwrap();
    });
    assert!(matches!(meet(&dir.socket(), "here", &asked(Hub::Sound)), Start::Shown));
    assert_eq!(told.recv().unwrap(), asked(Hub::Sound));
    assert!(matches!(meet(&dir.socket(), "elsewhere", &asked(Hub::Sound)), Start::First(_)), "another desktop");

    dir.signal("-KILL");
    dir.start(&atmosd());
    // Until it has said that it is there, another would open.
    until("sign that it is known", || matches!(meet(&dir.socket(), "here", &asked(Hub::Idle)), Start::Shown));
    assert_eq!(told.recv().unwrap(), asked(Hub::Idle));
    assert!(matches!(meet(&dir.socket(), "here", &asked(Hub::Power)), Start::First(_)), "it opens its own then");
}

/// Atmos can be started again just as the open window says that it is there. It is asked before it is answered then,
/// and still comes.
#[test]
fn a_window_is_asked_for_as_it_opens() {
    let dir = Dir::new("asked");
    let asked = Asked { goal: Some(Goal::Page(Hub::Sound)), token: "a token".into() };
    let called = json!({"event": "called", "result": {"call": "1", "wanted": {"call": "sound", "token": "a token"}}});
    let first = json!({"id": 1, "ok": true, "result": {"shown": false}});
    only_send(UnixListener::bind(dir.socket()).unwrap(), sent(&[hello(), called, first]));
    let Start::First(listener) = meet(&dir.socket(), "here", &asked) else { panic!("it is the first") };
    let (tell, told) = std::sync::mpsc::channel();
    listener.serve(move |asked, _| tell.send(asked).unwrap());
    assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(asked));
}

/// A search has what atmosd finds as it is typed, and leads to where it is.
#[test]
fn a_search_finds_what_atmosd_knows() {
    let dir = Dir::new("names");
    let _atmosd = dir.made_up();
    let mut s = AppState { active_hub: Hub::Home, ..AppState::default() };
    s.feed = dir.feed(Hub::Home).0;
    let mut rt = shown(s);
    wait(&mut rt, "page", &|s| s.feed.page().is_some());
    rt.state.open_search();
    rt.state.look_for("tokyo");
    let first = |s: &AppState| s.found().first().map(|found| found.label.clone());
    wait(&mut rt, "theme", &|s| first(s).as_deref() == Some("Tokyo Night"));
    rt.state.clear_search();
    wait(&mut rt, "end", &|s| first(s).is_none());
}

/// What a window has seen, and how it was set to show that, is there for the next one before that is drawn. All of
/// it comes from atmosd. Without one, a window opens all the same.
#[test]
fn a_window_opens_like_the_last_one() {
    let dir = Dir::new("last");
    let running = dir.made_up();
    let window = || {
        let mut s = AppState { active_hub: Hub::Sound, ..AppState::default() };
        s.feed = dir.feed(Hub::Sound).0;
        atmos::live::begin(&mut s);
        s
    };
    let first = window();
    assert_eq!((&first.views, &first.memory), (&Default::default(), &Default::default()));
    let mut rt = shown(first);
    rt.frame(0.016);
    assert!(rt.state.fold_sidebar());
    rt.state.run(&Call::set("atmos.chart_span", "month"));
    wait(&mut rt, "lists that atmosd has kept", &|s| {
        !s.memory.lists.is_empty() && s.memory.news().is_none() && s.feed.busy().next().is_none()
    });
    let mut next = window();
    assert_eq!(next.views, rt.state.views);
    assert!(next.views.folded && !next.memory.colors.is_empty());
    assert_eq!(next.memory.lists, rt.state.memory.lists);
    // Both can be undone. What a window has seen is nothing that anybody changed.
    next.feed.show(Hub::Changes);
    let changes = item(&mut next.feed, "list atmos.changes", |list| list.rows.len() == 2);
    let mut changed: Vec<_> = changes.rows.iter().map(|row| row.title.as_str()).collect();
    changed.sort_unstable();
    assert_eq!(changed, ["Home: Compact sidebar", "Monitor: Time range"]);

    drop(running);
    std::fs::remove_file(dir.socket()).unwrap();
    let from = Instant::now();
    assert_eq!(window().views, Default::default());
    assert!(from.elapsed() < Duration::from_secs(1), "it waited {:?}", from.elapsed());
}

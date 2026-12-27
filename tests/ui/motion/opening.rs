//! A page that is opened is there at once.

use crate::{
    Atmosd, DAY, Reading, State, app, frames, machine, placeholders, point, recorded, settle, table, texts, unknown,
    unread,
};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Whoever walks through the pages with the keys sees one at a time, at once.
#[test]
fn pages_change_at_once() {
    let mut rt = app(machine(Hub::Displays), (1040.0, 720.0));
    let seen = |rt: &Runtime<AppState>| -> Vec<(String, f32)> {
        let page = |k: &str| k.starts_with("page-scroll-");
        let all = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(page));
        all.filter(|e| e.opacity > 0.0).map(|e| (e.key.unwrap(), e.opacity)).collect()
    };
    for (i, hub) in ["windows", "workspaces", "bar"].into_iter().enumerate() {
        if i == 2 {
            let (x, y) = rt.find("nav-bar").unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        } else {
            rt.key(KeyEvent { key: Key::Command('j'), mods: Mods { ctrl: true, ..Mods::default() } });
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(
            seen(&rt),
            [format!("page-scroll-{hub}-scroll-area"), format!("page-scroll-{hub}")].map(|key| (key, 1.0))
        );
        if i < 2 {
            let more = frames(&mut rt);
            assert!(more <= 2, "{hub} moves for {more} frames");
        }
        settle(&mut rt);
    }
}

/// A page that was open before shows what was read then, from its first frame on, until it is read again.
#[test]
fn a_page_opened_again_is_there_at_once() {
    let blanks = |rt: &Runtime<AppState>| {
        rt.elements().iter().filter(|e| !e.exiting && e.label.as_deref() == Some("Reading")).count()
    };
    let mut rt = app(machine(Hub::Windows), (1040.0, 900.0));
    settle(&mut rt);
    let there = texts(&rt);
    rt.update(|s, _| s.open(Hub::Favorites));
    settle(&mut rt);
    rt.update(|s, _| s.open(Hub::Windows));
    rt.frame(1.0 / 60.0);
    assert_eq!(blanks(&rt), 0);
    settle(&mut rt);
    assert_eq!(texts(&rt), there);
}

/// However it is opened: a press and a shortcut draw the page before the next reading is taken in.
#[test]
fn a_page_opened_by_a_press_or_a_key_is_there_at_once() {
    let points = (0..12).map(|i| point(i, 20.0, 10.0, 60.0)).collect();
    let history = recorded(DAY, [("", points)]);
    let mut s = machine(Hub::Monitor);
    s.feed.put_history("cpu.usage", Ok(history));
    let mut rt = app(s, (1040.0, 1000.0));
    settle(&mut rt);
    let page = |rt: &Runtime<AppState>| {
        let all = rt.elements().into_iter().filter(|e| e.path.contains("page-scroll") && !e.exiting);
        all.map(|e| (e.path, e.text, e.rect.map(f32::round))).collect::<Vec<_>>()
    };
    let monitor = page(&rt);
    let (x, y) = rt.find("nav-home").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.active_hub, Hub::Home);
    assert_eq!(placeholders(&rt), 0, "pressed");
    settle(&mut rt);
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.active_hub, Hub::Monitor);
    let at_once = page(&rt);
    assert_eq!(at_once.len(), monitor.len(), "back");
    assert_eq!(at_once, monitor, "back");
}

/// The page that the pointer comes to is read before it is pressed.
#[test]
fn a_page_is_read_ahead() {
    let mut rt = app(unread(Hub::Home, AppState::default().memory), (1040.0, 900.0));
    settle(&mut rt);
    let follows = |rt: &Runtime<AppState>| rt.state.feed.standin().near.contains(&"windows".into());
    assert!(!follows(&rt));
    let (x, y) = rt.find("nav-windows").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert!(follows(&rt));
}

/// A page that is opened is there at once, however it was opened, and not faded in part by part.
#[test]
fn a_page_does_not_fade_in() {
    for press_ in [true, false] {
        let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
        settle(&mut rt);
        if press_ {
            let (x, y) = rt.find("nav-displays").unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        } else {
            rt.update(|s, _| s.open(Hub::Displays));
        }
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let all = rt.elements();
        let title = all.iter().find(|e| e.path.ends_with("/page-header/title")).unwrap();
        assert!(title.text.as_deref() == Some("Displays") && title.opacity > 0.99, "{press_}: {}", title.opacity);
        // Nor does its path slide into place.
        let slash = |rt: &Runtime<AppState>| {
            rt.elements().iter().find(|e| e.text.as_deref() == Some("/") && e.rect[0] > 240.0).unwrap().rect[0]
        };
        let now = slash(&rt);
        settle(&mut rt);
        assert!((slash(&rt) - now).abs() < 0.6, "{press_}: {now} is not {}", slash(&rt));
    }
}

/// What had a placeholder is there as soon as it is read, and so is a row that wasn't there before.
#[test]
fn what_is_read_does_not_fade_in() {
    let display = |name: &str, title: &str| {
        json!({
            "name": name, "title": title, "called": title, "on": true, "mode": "1x1@60", "modes": [], "resolutions": [],
            "rates": [], "scale": 1, "scales": [], "rotation": "0", "rotations": [], "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
        })
    };
    let (first, second) = (display("eDP-1", "Built-in display"), display("DP-1", "Dell"));
    for frames in [1, 8, 30] {
        let wait = |rt: &mut Runtime<AppState>, frames: usize| (0..frames).for_each(|_| _ = rt.frame(1.0 / 60.0));
        let mut rt = app(unknown(Hub::Displays), (1040.0, 900.0));
        // An app that has been open for a while opens the page.
        rt.state.open(Hub::Sound);
        rt.invalidate();
        wait(&mut rt, 60);
        rt.state.open(Hub::Displays);
        rt.invalidate();
        wait(&mut rt, frames);
        let seen = |rt: &Runtime<AppState>, title: &str| {
            let all = rt.elements();
            let of = all.iter().filter(|e| e.text.as_deref() == Some(title) && e.path.ends_with(" label"));
            of.map(|e| e.opacity).next().unwrap_or_else(|| panic!("no {title}"))
        };
        // The list is made of this, too, and waits for both.
        rt.state.feed.put("displays.light", Reading { state: State::Ok, ..Reading::default() });
        rt.state.feed.put("displays.connected", table(json!([first])));
        wait(&mut rt, 2);
        assert!(seen(&rt, "Built-in display") > 0.99, "after {frames} frames");
        wait(&mut rt, 30);
        rt.state.feed.put("displays.connected", table(json!([first, second])));
        wait(&mut rt, 2);
        assert!(seen(&rt, "Built-in display") > 0.99);
        // Rows make room for a new one at once, so it is there at once too.
        assert!(seen(&rt, "Dell") > 0.99, "after {frames} frames");
    }
}

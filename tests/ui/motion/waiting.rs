//! What stands in for what is still being read.

use crate::{app, machine, reading, rect_of, remembering, settle, single, texts, unread};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;

/// What the machine didn't have the last time gets no room in the next window, and one that has come since
/// is remembered no more.
#[test]
fn what_is_missing_is_known_the_next_time() {
    let mut rt = app(machine(Hub::Power), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let none = Reading { state: State::Unavailable, reason: Some("no battery".into()), ..Reading::default() };
    rt.update(|s, _| s.metrics.put(Metric::BatteryCharge, none));
    settle(&mut rt);
    let memory = rt.state.memory.clone();
    assert_eq!(memory.missing.get("battery.charge").map(|why| why.reason.as_str()), Some("no battery"));

    let next = remembering(memory);
    let mut rt = app(AppState { active_hub: Hub::Power, ..next }, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let said = texts(&rt);
    assert!(said.iter().any(|t| t == "No battery"), "{:?}", &said[40..]);
    assert!(!rt.state.metrics.heard(), "nothing was read yet");
    rt.update(|s, _| {
        s.metrics.put(Metric::BatteryCharge, single(State::Ok, atmos::metrics::Value::Number(50.0)));
    });
    settle(&mut rt);
    assert!(!rt.state.memory.missing.contains_key("battery.charge"));
}

/// The preview of the desktop isn't drawn before it is known how windows are laid out.
#[test]
fn the_preview_waits_for_what_it_shows() {
    for hub in [Hub::Windows, Hub::Bar] {
        let before = app(unread(hub, AppState::default().memory), (1040.0, 900.0));
        assert!(!before.elements().iter().any(|e| e.path.ends_with("/tiles")), "{hub:?}");
        let after = app(machine(hub), (1040.0, 900.0));
        assert!(after.elements().iter().any(|e| e.path.ends_with("/tiles")), "{hub:?}");
        assert_eq!(rect_of(&before, "/screen"), rect_of(&after, "/screen"), "{hub:?}");
    }
}

/// Without a touchpad its settings are one line, also while the page is read the next time.
#[test]
fn a_missing_touchpad_is_known_the_next_time() {
    let mut s = machine(Hub::Input);
    s.metrics.put(Metric::InputDevices, reading(State::Ok, []));
    let mut rt = app(s, (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let was = rect_of(&rt, "/section-1");
    let next = AppState { active_hub: Hub::Input, ..remembering(rt.state.memory.clone()) };
    let mut rt = app(next, (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "/section-1"), was);
}

/// What stands for a list that is being read stays in its card, and apart from each other.
#[test]
fn lists_being_read_stay_in_their_cards() {
    let mut seen = 0;
    for &hub in Hub::ALL {
        for width in [420.0, 480.0, 1040.0] {
            let mut s = machine(hub);
            for &metric in Metric::ALL {
                s.metrics.put(metric, reading(State::Pending, []));
            }
            let all = app(s, (width, 1400.0)).elements();
            // The cards of the displays are laid out in their own way.
            let of_a_row =
                |path: &str| path.contains(" reading ") && path.ends_with("/control") && !path.contains("/unread-");
            for control in all.iter().filter(|e| of_a_row(&e.path)) {
                let row = control.path.strip_suffix("/control").unwrap();
                let of = |end: &str| all.iter().find(|e| e.path == format!("{row}{end}")).unwrap().rect;
                let (card, labels, hint, control) = (of(""), of("/labels"), of("/labels/hint"), control.rect);
                assert_eq!(control[2], 56.0, "{row} at {width}");
                assert!(control[0] + control[2] <= card[0] + card[2], "{row} at {width}: {control:?} in {card:?}");
                assert!(hint[0] + hint[2] < control[0] && hint[2] > 0.0, "{row} at {width}: {hint:?}, {control:?}");
                assert!(labels[0] >= card[0]);
                seen += 1;
            }
        }
    }
    assert!(seen > 50, "only {seen}");
}

/// The text that takes the place of a placeholder starts from a color of the theme. From none it
/// would flash up white.
#[test]
fn placeholders_do_not_flash() {
    for &hub in Hub::ALL {
        let mut s = AppState { active_hub: hub, ..AppState::default() };
        s.memory.lists.insert("displays list displays.connected".into(), Default::default());
        let rt = app(s, (1040.0, 3000.0));
        let all = rt.elements();
        for blank in all.iter().filter(|e| e.label.as_deref() == Some("Reading") && e.text.is_some()) {
            let color = blank.text_color.unwrap();
            assert!(color.r < 0.99 || color.g < 0.99 || color.b < 0.99, "{hub:?}: {}", blank.path);
        }
    }
}

/// Placeholders are at their strongest as they appear, as most are gone a moment later. With less motion they
/// stay so.
#[test]
fn placeholders_are_seen_at_once() {
    for still in [false, true] {
        let mut rt = app(AppState { active_hub: Hub::Hardware, ..AppState::default() }, (1040.0, 900.0));
        rt.reduced_motion = still;
        rt.state.active_hub = Hub::Sound;
        rt.invalidate();
        for _ in 0..24 {
            rt.frame(1.0 / 60.0);
        }
        let all = rt.elements();
        let blank = all.iter().find(|e| !e.exiting && e.label.as_deref() == Some("Reading")).unwrap();
        assert!(blank.opacity > 0.8, "{still}: {}", blank.opacity);
    }
}

/// While displays are read, their cards have a heading and a line for each setting, and are as high as before.
#[test]
fn cards_of_displays_keep_their_shape() {
    let read = app(machine(Hub::Displays), (1040.0, 1800.0));
    let cards = |rt: &Runtime<AppState>, name: &str| -> Vec<[f32; 4]> {
        let own = |path: &str| path.rsplit('/').next().is_some_and(|key| key.starts_with(name));
        rt.elements().iter().filter(|e| own(&e.path)).map(|e| e.rect).collect()
    };
    let after = cards(&read, "card ");
    let rt = app(unread(Hub::Displays, read.state.memory.clone()), (1040.0, 1800.0));
    let before = cards(&rt, "unread-");
    assert!(!after.is_empty() && before.len() == after.len(), "{before:?} {after:?}");
    let end = |all: &[[f32; 4]]| all.last().map(|[_, y, _, h]| y + h).unwrap();
    assert!((end(&before) - end(&after)).abs() < 1.0, "{before:?} {after:?}");
    let lines = rt.elements().iter().filter(|e| e.path.contains("/unread-0/") && e.path.ends_with("/control")).count();
    assert_eq!(lines, 4, "resolution, refresh rate, scale and rotation");
}

/// A row of a list that had one line the last time has one while it is read, and is as high.
#[test]
fn placeholders_have_the_lines_of_their_rows() {
    for low in [0b10, 0b01] {
        let mut s = AppState { active_hub: Hub::Services, ..AppState::default() };
        let key = atmos::ui::page::lists(Hub::Services).next().unwrap().0;
        s.memory.lists.insert(key, atmos::memory::Room { rows: 2, height: 100.0, low });
        let all = app(s, (1040.0, 1400.0)).elements();
        for i in 0..2 {
            let row = all.iter().find(|e| e.path.ends_with(&format!(" reading {i}"))).unwrap();
            let one = low >> i & 1 == 1;
            assert_eq!(row.rect[3], if one { 44.0 } else { 56.0 }, "{low:b} {i}");
            let hint = all.iter().any(|e| e.path == format!("{}/labels/hint", row.path));
            assert_eq!(hint, !one, "{low:b} {i}");
        }
    }
}

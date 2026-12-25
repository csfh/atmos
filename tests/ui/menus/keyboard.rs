//! Choosing from the keyboard.

use super::choices;
use crate::{app, asked, key, machine, press, settle, single};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// Tab comes to what is chosen, not to what is first. Arrows look through the themes without
/// applying any.
#[test]
fn choices_are_entered_at_the_chosen_one() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    let focused =
        |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
    press(&mut rt, "accent-green");
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    asked(&mut rt);
    press(&mut rt, "nav-appearance");
    let mut stops = Vec::new();
    for _ in 0..80 {
        key(&mut rt, Key::Tab);
        let at = focused(&rt);
        stops.push(at.rsplit('/').next().unwrap_or_default().to_string());
        if at.ends_with("/theme-tokyo-night") {
            key(&mut rt, Key::Right);
            assert!(focused(&rt).ends_with("/theme-catppuccin-latte"));
            assert!(rt.state.metrics.unsent.iter().all(|sent| sent["key"] != "appearance.theme"), "it was applied");
            key(&mut rt, Key::Left);
        }
    }
    let at = |start: &str| {
        let mut all: Vec<_> = stops.iter().filter(|stop| stop.starts_with(start)).cloned().collect();
        all.dedup();
        all
    };
    assert_eq!(at("theme-"), ["theme-tokyo-night"], "{stops:?}");
    assert_eq!(at("accent-"), ["accent-green"], "{stops:?}");
}

/// A short menu has no search field: letters lead to an option, and so do the keys for the ends.
#[test]
fn a_short_menu_is_worked_from_the_keyboard() {
    let names: Vec<_> = ["Alpha", "Beta", "Bravo", "Charlie", "Delta"].map(String::from).into();
    let last = Key::Text("d".into());
    for (keys, want) in [
        (vec![last], "Delta"),
        (vec![Key::Text("b".into())], "Beta"),
        (vec![Key::Text("b".into()), Key::Text("r".into())], "Bravo"),
        (vec![Key::Home], "Alpha"),
        (vec![Key::End], "Delta"),
        (vec![Key::PageUp], "Alpha"),
        (vec![Key::PageDown], "Delta"),
        (vec![Key::Down], "Delta"),
        (vec![Key::Up, Key::Up], "Beta"),
    ] {
        let mut rt = app(choices(&names, "Charlie"), (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        keys.iter().for_each(|to| key(&mut rt, to.clone()));
        settle(&mut rt);
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none(), "{keys:?} choose nothing");
        assert_eq!(asked(&mut rt)["value"], want, "{keys:?}");
    }
}

/// The control of a setting stays the same when what the machine offers for it changes.
#[test]
fn a_choice_keeps_its_control() {
    use atmos::metrics::{Kind, Offered};
    for (hub, metric) in [
        (Hub::Sound, Metric::AudioOutput),
        (Hub::Sound, Metric::AudioInput),
        (Hub::System, Metric::SystemTimezone),
        (Hub::Network, Metric::NetworkDns),
        (Hub::Appearance, Metric::AppearanceFont),
    ] {
        assert!(metric.kind() == Kind::Choice && metric.options().is_none(), "{metric:?}");
        for count in [1, 2, 4, 5, 20] {
            let mut s = machine(hub);
            let options = (0..count).map(|i| Offered::new(format!("o{i}"), format!("One {i}"))).collect();
            s.metrics.put(metric, Reading { options, ..single(State::Ok, Value::Text("o0".into())) });
            let rt = app(s, (1040.0, 2400.0));
            let menu = rt.elements().iter().any(|e| e.key.as_deref() == Some(&format!("{}-trigger", metric.name())));
            assert!(menu, "{metric:?} with {count} options is no menu");
        }
    }
    // Options that are always the same are all in view.
    let rt = app(machine(Hub::Bar), (1040.0, 2400.0));
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("bar.position-options")));
}

/// A menu opens with the highlight on what is chosen, and the first arrow moves it, also when the
/// pointer has opened it.
#[test]
fn the_first_arrow_moves_in_a_menu() {
    let trigger = "list displays.connected eDP-1 Scale-trigger";
    let open = || {
        let mut rt = app(machine(Hub::Displays), (1040.0, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, trigger);
        rt
    };
    let lit = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let of = all.iter().filter(|e| e.role == "option" && e.fill.a > 0.0);
        of.map(|e| e.path.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    let at = |rt: &Runtime<AppState>| {
        rt.elements().iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap()
    };
    for (arrow, to) in [(Key::Down, "1.6"), (Key::Up, "1.33"), (Key::Text("2".into()), "2")] {
        let mut rt = open();
        assert_eq!((at(&rt), lit(&rt)), ("option-1.57".into(), vec!["option-1.57".to_string()]));
        key(&mut rt, arrow.clone());
        assert_eq!(at(&rt), format!("option-{to}"), "{arrow:?}");
        assert!(!lit(&rt).contains(&"option-1.57".into()), "{arrow:?}: two are lit");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt)["value"]["scale"], json!(to));
    }
    // Enter keeps what is chosen, and closes the menu.
    let mut rt = open();
    key(&mut rt, Key::Enter);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());

    // The pointer takes the highlight along, and the arrows go on from there.
    let mut rt = open();
    for (over, lights) in [("option-1.57", "option-1.57"), ("option-2", "option-2"), ("option-1.57", "option-1.57")] {
        let (x, y) = rt.find(over).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(at(&rt), lights);
    }
    key(&mut rt, Key::Down);
    assert_eq!(at(&rt), "option-1.6");
}

/// The arrows open a menu from its button, as Enter and Space do, and in it letters lead to a line.
#[test]
fn a_menu_opens_with_the_arrows() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).map(|key| key.to_string()).unwrap_or_default()
    };
    for opener in [Key::Up, Key::Down, Key::Enter, Key::Text(" ".into())] {
        for (hub, button, menu) in
            [(Hub::Home, "live", "service"), (Hub::Input, "input.caps_lock-trigger", "input.caps_lock")]
        {
            let mut rt = app(machine(hub), (1040.0, 900.0));
            rt.on_key = Some(atmos::ui::on_key);
            for _ in 0..60 {
                if focused(&rt) == button {
                    break;
                }
                key(&mut rt, Key::Tab);
            }
            assert_eq!(focused(&rt), button);
            key(&mut rt, opener.clone());
            settle(&mut rt);
            assert!(matches!(&rt.state.overlay, Some(Overlay::Menu(of)) if of == menu), "{button} with {opener:?}");
            assert!(rt.state.metrics.unsent.is_empty(), "{button} with {opener:?} chose something");
            key(&mut rt, Key::Escape);
            settle(&mut rt);
            assert_eq!(focused(&rt), button);
        }
    }

    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "live");
    for (typed, line) in
        [(Key::Text("r".into()), "service-restart"), (Key::Right, "service-restart"), (Key::Up, "service-collect")]
    {
        key(&mut rt, typed);
        settle(&mut rt);
        assert_eq!(focused(&rt), line);
    }
}

/// Arrows choose what they come to. Held down, they show each choice, but set only the first and the
/// last, and one step takes all of it back.
#[test]
fn choices_that_are_gone_through_are_one_change() {
    let sent = |rt: &mut Runtime<AppState>, metric: Metric| -> Vec<String> {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        all.iter().filter(|a| a["key"] == metric.name()).map(|a| a["value"].as_str().unwrap().into()).collect()
    };
    let rest = |rt: &mut Runtime<AppState>| (0..30).for_each(|_| _ = rt.frame(1.0 / 60.0));
    for (hub, metric, first, by) in [
        (Hub::Appearance, Metric::AppearanceAccent, "accent-blue", ["teal", "green", "yellow", "orange"]),
        (Hub::Input, Metric::InputAcceleration, "input.acceleration-default", ["flat", "adaptive", "default", "flat"]),
    ] {
        let start = first.rsplit('-').next().unwrap();
        let open = || {
            let mut rt = app(machine(hub), (1040.0, 1600.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            rt.state.metrics.put(metric, single(State::Ok, Value::Text(start.into())));
            rt.invalidate();
            settle(&mut rt);
            // What is chosen already isn't set again.
            press(&mut rt, first);
            assert!(sent(&mut rt, metric).is_empty(), "{first}");
            rt
        };

        let mut rt = open();
        for to in by {
            key(&mut rt, Key::Right);
            assert_eq!(rt.state.metrics.text(metric), Some(to), "it shows at once");
            rt.frame(1.0 / 30.0);
        }
        assert_eq!(sent(&mut rt, metric), [by[0]], "the first doesn't wait");
        rest(&mut rt);
        // Back at the first one, there is nothing left to set.
        let last = if by[3] == by[0] { vec![] } else { vec![by[3].to_string()] };
        assert_eq!(sent(&mut rt, metric), last);
        assert_eq!(rt.state.metrics.text(metric), Some(by[3]));

        assert!(rt.state.go_over(false));
        assert_eq!(sent(&mut rt, metric), [start], "one step takes all of it back");
        assert!(!rt.state.go_over(false), "there is more to take back");
        assert!(rt.state.go_over(true));
        assert_eq!(sent(&mut rt, metric), [by[3]]);

        // One after the other they are changes of their own.
        let mut rt = open();
        for to in &by[..2] {
            key(&mut rt, Key::Right);
            rest(&mut rt);
            assert_eq!(sent(&mut rt, metric), [*to]);
        }
        assert!(rt.state.go_over(false));
        assert_eq!(sent(&mut rt, metric), [by[0]]);

        // Leaving the page sets it at once, rather than never.
        let mut rt = open();
        (0..2).for_each(|_| key(&mut rt, Key::Right));
        press(&mut rt, "nav-home");
        assert_eq!(sent(&mut rt, metric), by[..2]);
    }
}

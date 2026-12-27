//! Undoing the last change, and doing it again. atmosd knows which that is, and does it.

use crate::{app, asked, done, key, machine, now, on_trial, press, put_changes, rect_of, settle, texts};
use atmos::metrics::{Action, Call, Metric, Turn, Value};
use atmos::state::Lever;
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

const UNDO: (Key, bool) = (Key::Command('z'), false);
const REDO: (Key, bool) = (Key::Command('z'), true);

fn ctrl(rt: &mut Runtime<AppState>, (key, shift): (Key, bool)) {
    rt.key(KeyEvent { key, mods: Mods { ctrl: true, cmd: true, shift, ..Mods::default() } });
    settle(rt);
}

/// Of the button with this key.
fn label(rt: &Runtime<AppState>, key: &str) -> Option<String> {
    rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone())
}

fn firewall(next: &str) -> Json {
    json!({"id": "7", "name": "security.firewall", "was": "true", "now": "false", next: true, "next": next})
}

/// What Ctrl+Z does can be pressed too, in the bar at the top, which says what it would undo.
#[test]
fn a_change_can_be_undone_with_the_mouse() {
    for w in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Security), (w, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        assert_eq!((label(&rt, "take-back"), label(&rt, "make-again")), (None, None), "nothing was changed yet");
        let beside = |rt: &Runtime<AppState>| ["/live", "/favorite", "/breadcrumb"].map(|key| rect_of(rt, key));
        let was_beside = beside(&rt);
        let lists = |rt: &mut Runtime<AppState>, row: Json| {
            put_changes(&mut rt.state, [row]);
            rt.invalidate();
            settle(rt);
        };
        lists(&mut rt, firewall("undo"));
        assert_eq!(label(&rt, "take-back").as_deref(), Some("Undo: Firewall"));
        assert_eq!(label(&rt, "make-again").as_deref(), Some("Redo"));
        assert_eq!(beside(&rt), was_beside, "they moved");
        let place = rect_of(&rt, "/take-back");
        let [way, live] = [was_beside[2], was_beside[0]];
        assert!(place[0] > way[0] + way[2] && place[0] + 2.0 * place[2] <= live[0], "{place:?}");
        // Nothing is asked for by the one that has nothing to do.
        press(&mut rt, "make-again");
        assert!(rt.state.metrics.unsent.is_empty());

        // Also from a search, where the key would undo what was typed. In a narrow window that lies over the page.
        if w > 1000.0 {
            rt.state.open_search();
        }
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt), json!({"op": "changes.undo"}));
        lists(&mut rt, firewall("redo"));
        assert_eq!(rect_of(&rt, "/take-back"), place);
        assert_eq!(label(&rt, "take-back").as_deref(), Some("Undo"));
        assert_eq!(label(&rt, "make-again").as_deref(), Some("Redo: Firewall"));
        press(&mut rt, "make-again");
        assert_eq!(asked(&mut rt), json!({"op": "changes.redo"}));

        // What is on trial has a way back of its own.
        on_trial(&mut rt.state);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), None);
    }
    // Of a list it says which row.
    let mut s = machine(Hub::Hooks);
    put_changes(
        &mut s,
        [
            json!({"id": "1", "name": "hooks.set", "of": "theme-set", "of_called": "Theme set", "item": "theme-set", "was": "On", "now": "Off", "undo": true, "next": "undo"}),
        ],
    );
    let rt = app(s, (1040.0, 900.0));
    let says = label(&rt, "take-back").unwrap();
    assert!(says.ends_with(" · Theme set"), "{says}");
}

/// Ctrl+Z undoes the last change, with Shift the other way, and what atmosd has done is told.
#[test]
fn the_keys_undo_and_redo() {
    let mut rt = app(machine(Hub::Power), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    ctrl(&mut rt, UNDO);
    ctrl(&mut rt, REDO);
    assert!(rt.state.metrics.unsent.is_empty(), "nothing was changed yet");

    let volume = |next: &str| json!({"id": "3", "name": "audio.microphone_volume", "was": "40", "now": "70", next: true, "next": next});
    let mut id = 1_000_000;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<Json, &str>, then: Json| {
        id += 1;
        rt.state.metrics.answer(id, how.map(|change| done("", change)).map_err(Into::into));
        put_changes(&mut rt.state, [then]);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    put_changes(&mut rt.state, [volume("undo")]);
    ctrl(&mut rt, REDO);
    assert!(rt.state.metrics.unsent.is_empty(), "nothing was undone yet");
    ctrl(&mut rt, UNDO);
    assert_eq!(asked(&mut rt), json!({"op": "changes.undo"}));
    assert!(!texts(&rt).iter().any(|t| t.starts_with("Back to")), "it isn't done yet");
    answer(&mut rt, Err("the microphone is gone"), volume("undo"));
    assert!(says(&rt, "The microphone is gone."), "{:?}", texts(&rt));
    // That can be tried again.
    ctrl(&mut rt, UNDO);
    assert_eq!(asked(&mut rt), json!({"op": "changes.undo"}));
    answer(&mut rt, Ok(volume("redo")), volume("redo"));
    assert!(says(&rt, "Back to 40%") && says(&rt, "Microphone volume"), "{:?}", texts(&rt));
    ctrl(&mut rt, UNDO);
    assert!(rt.state.metrics.unsent.is_empty(), "there is nothing before that");
    ctrl(&mut rt, REDO);
    assert_eq!(asked(&mut rt), json!({"op": "changes.redo"}));
    answer(&mut rt, Ok(volume("undo")), volume("undo"));
    assert!(says(&rt, "Changed to 70% again") && !says(&rt, "Back to 40%"), "{:?}", texts(&rt));
}

/// What is still under way is the last change, though atmosd doesn't list it yet. It waits for that. Somebody who
/// types undoes what was typed.
#[test]
fn what_is_under_way_is_undone_too() {
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.state.set_level(&Lever::of(Metric::DisplaysBrightness, "eDP-1"), 70.0);
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    rt.state.metrics.unsent.clear();
    ctrl(&mut rt, UNDO);
    assert!(rt.state.metrics.unsent.is_empty(), "while something is typed");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    ctrl(&mut rt, UNDO);
    assert_eq!(asked(&mut rt), json!({"op": "changes.undo"}));
}

/// Without atmosd nothing can be undone, and nothing says so either.
#[test]
fn nothing_is_undone_without_atmosd() {
    let mut s = machine(Hub::Security);
    put_changes(&mut s, [firewall("undo")]);
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.state.metrics.lose(Some("the Atmos service stopped"));
    rt.state.gone = Some((0.0, true));
    rt.invalidate();
    settle(&mut rt);
    ctrl(&mut rt, UNDO);
    assert!(rt.state.metrics.unsent.is_empty() && !rt.state.go_over(Turn::Undo));
}

/// A control that was just used shows what it is again as soon as that is undone, and not what was asked for.
#[test]
fn a_control_goes_back_with_its_change() {
    let call = Call::new(Action::DisplaysSetScale).with("display", "eDP-1").with("scale", "2");
    let scale = json!({"id": "4", "name": "displays.set_scale", "of": "Built-in display", "item": "eDP-1", "was": "1", "now": "2", "undo": true, "next": "undo", "until": now() + 9_000.0});
    for by_id in [true, false] {
        let mut s = machine(Hub::Displays);
        s.run(&call);
        s.metrics.answer(1_000_001, Ok(Default::default()));
        put_changes(&mut s, [scale.clone()]);
        assert!(s.metrics.asked(&call).is_some());
        let change = s.metrics.next(Turn::Undo).unwrap();
        if by_id {
            s.metrics.turn(Turn::Undo, &change);
        } else {
            s.metrics.turn_last(Turn::Undo);
        }
        assert!(s.metrics.asked(&call).is_none());
    }
}

/// Everything goes back only after a question, and the page lists what that is.
#[test]
fn everything_can_be_undone() {
    let mut s = machine(Hub::Changes);
    let plan = json!({"state": "ok", "at": 1, "rows": [
        {"id": "appearance.theme", "name": "appearance.theme", "was": "nord", "now": "gruvbox", "was_called": "Nord", "now_called": "Gruvbox"},
        {"id": "keys.add_shortcut 1", "name": "keys.add_shortcut", "of": "Paint", "password": true},
        {"id": "/home/user/.config/hypr/atmos.lua", "file": "/home/user/.config/hypr/atmos.lua", "does": "remove"},
        {"id": "x", "name": "displays.set_scale", "of": "Dell", "item": "DP-2", "was": "1", "now": "2", "was_called": "1×", "now_called": "2×", "why_not": "it isn't connected"},
    ]});
    s.metrics.put(Metric::AtmosResetPlan, serde_json::from_value(plan).unwrap());
    let mut rt = app(s, (1040.0, 1800.0));
    let all = texts(&rt);
    for told in [
        "Appearance: Theme",
        "Gruvbox → Nord",
        "Paint · asks for your password",
        "/home/user/.config/hypr/atmos.lua",
        "Remove",
        "Dell: 2× → 1× · it isn't connected",
    ] {
        assert!(all.iter().any(|t| t == told), "{told}: {all:?}");
    }
    press(&mut rt, "atmos.reset button");
    assert!(rt.state.metrics.unsent.is_empty(), "it doesn't ask");
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "atmos.reset", "value": {}}));
}

/// A key that stays down does its work once: undoing goes one step back, and the sidebar doesn't flicker.
#[test]
fn a_held_key_works_once() {
    let held = |key: Key, set_up: fn(&mut AppState)| {
        let mut s = machine(Hub::Power);
        set_up(&mut s);
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        let ev = KeyEvent { key, mods: Mods { ctrl: true, cmd: true, ..Mods::default() } };
        rt.key(ev.clone());
        settle(&mut rt);
        let first = asked(&mut rt);
        for _ in 0..3 {
            rt.repeat_key(ev.clone());
            settle(&mut rt);
        }
        assert!(rt.state.metrics.unsent.is_empty(), "{:?} again: {:?}", ev.key, rt.state.metrics.unsent);
        first["op"].clone()
    };
    let changed = |s: &mut AppState| put_changes(s, [firewall("undo")]);
    assert_eq!(held(Key::Command('z'), changed), "changes.undo");
    assert_eq!(held(Key::Command('z'), on_trial), "changes.undo");
    assert_eq!(held(Key::Enter, on_trial), "changes.keep");
    assert_eq!(held(Key::Command('b'), |_| ()), "metrics.set");
    assert_eq!(held(Key::Command('d'), |_| ()), "metrics.set");
}

/// The changes that sliders make as they are moved are asked for one after the other, and are one for atmosd.
#[test]
fn a_slider_only_sets() {
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    for to in [50.0, 60.0] {
        rt.state.metrics.set(Metric::AudioVolume, Value::Number(to));
        assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "audio.volume", "value": to}));
    }
}

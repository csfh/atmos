//! Dialogs in little room.

use crate::{SMALL, app, dialog_with, focused, key, long_reason, machine, rect_of, settle, text_size};
use atmos::state::{Overlay, Step};
use atmos::{AppState, Hub};
use atmos_protocol::view::Call;
use rune::{Key, Runtime};

/// The buttons of a dialog are there however much it has to say, and why it was refused is in view.
#[test]
fn a_dialog_fits_a_small_window() {
    for window in SMALL {
        for fields in 1..=2 {
            let mut s = machine(Hub::System);
            text_size(&mut s, 20.0);
            let asks = dialog_with(
                "Add a variable to the environment of every program",
                "What is running already doesn't see it until it is started again.",
                &[("name", "Name"), ("value", "Value")][..fields],
                "Add",
            );
            s.ask(&asks, &Call::set("system.hostname", ""));
            let Some(Overlay::Dialog(open)) = &mut s.overlay else { panic!("no dialog") };
            open.step = Step::Refused(long_reason(), None);
            s.scroll.to = Some("problem".into());
            let mut rt = app(s, window);
            let case = format!("{window:?} with {fields} fields");
            let inside =
                |[_, y, _, h]: [f32; 4], [_, top, _, tall]: [f32; 4]| y >= top - 0.5 && y + h <= top + tall + 0.5;
            let (dialog, body) = (rect_of(&rt, "/dialog"), rect_of(&rt, "/dialog/body-area/body"));
            assert!(inside(dialog, [0.0, 0.0, 0.0, window.1]), "{case}: {dialog:?}");
            assert!(inside(rect_of(&rt, "/dialog-accept"), dialog), "{case}: the buttons are outside");
            let why = rect_of(&rt, "/problem");
            assert!(why[1] + why[3] <= body[1] + body[3] + 0.5, "{case}: {why:?} is below {body:?}");
            // All of it can be read with the keyboard, from a field and from a button.
            for tabs in [0, fields + 1] {
                for _ in 0..tabs {
                    key(&mut rt, Key::Tab);
                }
                settle(&mut rt);
                for (way, part) in
                    [(Key::PageUp, "/dialog/body-area/body/held/about/title"), (Key::PageDown, "/problem")]
                {
                    for _ in 0..12 {
                        key(&mut rt, way.clone());
                        settle(&mut rt);
                    }
                    let (at, body) = (rect_of(&rt, part), rect_of(&rt, "/dialog/body-area/body"));
                    let shown = if way == Key::PageUp {
                        at[1] >= body[1] - 0.5
                    } else {
                        at[1] + at[3] <= body[1] + body[3] + 0.5
                    };
                    assert!(shown, "{case}, {tabs} tabs, {way:?}: {at:?} in {body:?}");
                }
            }
        }
    }
}

/// What of a long dialog is out of sight is reached with its scroll bar, which lies beside the fields, and
/// whoever types goes on typing.
#[test]
fn a_long_dialog_has_a_scroll_bar() {
    let mut s = machine(Hub::System);
    text_size(&mut s, 20.0);
    let body = [long_reason(), long_reason()].join(" ");
    let asks = dialog_with("Add a variable", &body, &[("name", "Name"), ("value", "Value")], "Add");
    s.ask(&asks, &Call::set("system.hostname", ""));
    let mut rt = app(s, (560.0, 420.0));
    settle(&mut rt);
    let typing = |rt: &Runtime<AppState>| focused(rt).map(|e| e.path.clone());
    let before = typing(&rt);
    assert!(before.is_some(), "no field has the focus");
    let (body, field) = (rect_of(&rt, "/dialog/body-area/body"), rect_of(&rt, "/dialog-name"));
    // It shows with the pointer at the edge.
    let x = body[0] + body[2] - 4.0;
    rt.pointer_move(x, body[1] + 4.0);
    settle(&mut rt);
    let thumb = |rt: &Runtime<AppState>| rect_of(rt, "/body-area/scroll-bar/thumb-slot/thumb");
    let bar = thumb(&rt);
    assert!(bar[3] > 0.0 && bar[3] < body[3], "{bar:?} of {body:?}");
    assert!(bar[0] >= field[0] + field[2], "{bar:?} covers the field {field:?}");
    for (to, part) in [(-400.0, "/about/title"), (800.0, "/dialog-value")] {
        let [_, y, _, h] = thumb(&rt);
        rt.pointer_move(x, y + h / 2.0);
        rt.pointer_down(x, y + h / 2.0);
        rt.pointer_move(x, y + to);
        rt.pointer_up(x, y + to);
        settle(&mut rt);
        let at = rect_of(&rt, part);
        assert!(at[1] >= body[1] - 0.5 && at[1] + at[3] <= body[1] + body[3] + 0.5, "{part}: {at:?} in {body:?}");
    }
    assert_eq!(typing(&rt), before, "the field lost the focus");
    // One that fits shows nothing of it.
    let seen = |rt: &Runtime<AppState>| {
        let thumb = rt.elements().into_iter().find(|e| e.path.ends_with("/body-area/scroll-bar/thumb-slot/thumb"));
        thumb.unwrap().fill.a > 0.0
    };
    assert!(seen(&rt));
    let Some(Overlay::Dialog(dialog)) = &mut rt.state.overlay else { panic!("the dialog closed") };
    dialog.asks.body = "Short.".into();
    text_size(&mut rt.state, 13.0);
    rt.invalidate();
    settle(&mut rt);
    assert!(!seen(&rt), "a dialog that fits has a scroll bar");
}

/// A name without spaces is whole where one is asked about it: it tells which one is meant.
#[test]
fn a_long_word_breaks_in_a_dialog() {
    let word = "A".repeat(120);
    let mut s = machine(Hub::Home);
    let asks = dialog_with(&format!("Forget {word}?"), &format!("What needs {word} stops."), &[], "Forget");
    s.ask(&asks, &Call::set("system.hostname", ""));
    let rt = app(s, (560.0, 700.0));
    let dialog = rect_of(&rt, "/dialog");
    for (end, font) in [("title", atmos::theme::type_::HEADING), ("text", atmos::theme::type_::BODY)] {
        let within = |path: &str| path.contains("/dialog/") && path.ends_with(&format!("/{end}"));
        let [x, _, w, h] = rt.elements().into_iter().find(|e| within(&e.path)).unwrap().rect;
        assert!(x + w <= dialog[0] + dialog[2], "{end} is wider than the dialog");
        let lines = (rune::text::advance(&word, font) / w).ceil();
        assert!(h >= lines * font.size, "{end} is {h} high, which is too low for {lines} lines");
    }
}

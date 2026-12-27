//! Undoing what was done to a row of a list: from the log, by the keys, and what is said of it.

use crate::{app, asked, done, machine, press, put_changes, settle, texts};
use atmos::metrics::{Done, Missed, Turn};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::{Value as Json, json};

/// Each entry of the log can be undone or made again by itself. Its row says how that goes.
#[test]
fn the_log_undoes_and_redoes() {
    let border = |turn: &str| json!({"id": "2", "name": "windows.border", "was": "2", "now": "4", turn: true});
    let blur = json!({"id": "1", "name": "windows.blur", "was": "true", "now": "false"});
    let mut s = machine(Hub::Changes);
    put_changes(&mut s, [border("undo"), blur.clone()]);
    let mut rt = app(s, (1040.0, 1200.0));
    rt.poll = Some(atmos::live::poll);
    let lists = |rt: &mut Runtime<AppState>, rows: [Json; 2]| {
        put_changes(&mut rt.state, rows);
        rt.invalidate();
        settle(rt);
    };
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    // A later change of the same thing has to go first, which atmosd knows.
    assert!(rt.find("list atmos.changes 1 button 0").is_none());
    press(&mut rt, "list atmos.changes 2 button 0");
    assert_eq!(asked(&mut rt), json!({"op": "changes.undo", "key": "2"}));
    assert!(says(&rt, "Working…"), "{:?}", texts(&rt));
    rt.state.metrics.answer(1_000_001, Err("Hyprland refused it".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "Hyprland refused it.") && rt.state.toasts.all.is_empty(), "{:?}", texts(&rt));

    press(&mut rt, "list atmos.changes 2 button 0");
    assert_eq!(asked(&mut rt), json!({"op": "changes.undo", "key": "2"}));
    rt.state.metrics.answer(1_000_002, Ok(done("", border("redo"))));
    let mut undone = border("redo");
    undone["undone"] = json!(true);
    lists(&mut rt, [undone, blur]);
    assert!(says(&rt, "2 px → 4 px · undone") && !says(&rt, "Hyprland refused it."), "{:?}", texts(&rt));
    assert!(rt.state.toasts.all.is_empty(), "its row says so");
    press(&mut rt, "list atmos.changes 2 button 0");
    assert_eq!(asked(&mut rt), json!({"op": "changes.redo", "key": "2"}));
}

/// What a key has undone may be far from the open page. It is told in the words of its own.
#[test]
fn what_was_undone_is_told() {
    let told = |turn: Turn, done: &dyn Fn(Json) -> Done, mut change: Json| {
        change["id"] = json!("1");
        change["next"] = json!(if turn == Turn::Undo { "undo" } else { "redo" });
        let mut s = machine(Hub::Power);
        put_changes(&mut s, [change.clone()]);
        assert!(s.go_over(turn));
        change["at"] = json!(1.0);
        s.metrics.answer(1_000_001, Ok(done(change)));
        s.tell(1.0);
        let toast = s.toasts.all.last().unwrap_or_else(|| panic!("nothing is said")).clone();
        (toast.hub, toast.text, toast.failed)
    };
    let of = |name: &str, of: &str, was: &str, now: &str| json!({"name": name, "of": of, "item": "a", "was": was, "now": now});
    let cases = [
        (
            Turn::Undo,
            json!({"name": "displays.night_light", "was": "true", "now": "false"}),
            Hub::Displays,
            "Back to On",
        ),
        (Turn::Undo, of("network.vpn", "Work", "Off", "On"), Hub::Network, "Work: Back to Off"),
        (Turn::Redo, of("network.vpn", "Work", "Off", "On"), Hub::Network, "Work: Changed to On again"),
        (
            Turn::Undo,
            json!({"name": "hooks.set", "of": "font-set.d/show", "of_called": "Show", "item": "a", "was": "Off", "now": "On"}),
            Hub::Hooks,
            "Show: Back to Off",
        ),
        (
            Turn::Undo,
            json!({"name": "keys.add_shortcut", "of": "Notes", "item": "a"}),
            Hub::Keybindings,
            "Notes: Undone",
        ),
        (
            Turn::Redo,
            json!({"name": "keys.remove_shortcut", "of": "Notes", "item": "a"}),
            Hub::Keybindings,
            "Notes: Done again",
        ),
        (Turn::Undo, of("displays.set_brightness", "Dell", "62%", "80%"), Hub::Displays, "Dell: Back to 62%"),
    ];
    for (turn, change, hub, words) in cases {
        let (page, text, failed) = told(turn, &|change| done("", change), change.clone());
        assert!(page == hub && text.ends_with(words) && !failed, "{change}: {page:?} {text}");
    }
    // What of a profile couldn't be put back is told.
    let profile =
        json!({"name": "profiles.use", "of": "Night", "item": "Night", "settings": ["windows.border", "bar.size"]});
    let missed = Missed { names: vec!["windows.border".into()], reason: "the change had no effect".into() };
    let partly = |change| Done { missed: vec![missed.clone()], ..done("1 setting changed.", change) };
    let (_, text, failed) = told(Turn::Undo, &partly, profile);
    assert_eq!(text, "1 setting changed. Couldn't change Border in Windows: the change had no effect.");
    assert!(failed);
}

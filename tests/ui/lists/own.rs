//! The lists of what somebody added: shortcuts, Compose sequences, variables and web apps.

use crate::{Atmosd, app, asked, key, machine, plain, press, settle, texts, value, write};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::{Value as Json, json};

/// Asks for what an action needs, sends that, and answers.
fn sent(rt: &mut Runtime<AppState>, id: u32, action: &str, value: &Json) {
    assert_eq!(asked(rt), json!({"op": "actions.run", "key": action, "value": value}));
    rt.state.feed.answer(1_000_000 + id, Ok(Default::default()));
    rt.invalidate();
    settle(rt);
}

#[test]
fn a_shortcut_is_added_changed_and_removed() {
    let mut s = machine(Hub::Keybindings);
    let rows = json!({"state": "ok", "at": 1, "rows": [
        {"id": "Super + Y", "keys": "Super + Y", "does": "Notes", "also": [], "command": "foot nvim"},
    ]});
    s.feed.put("keys.shortcuts", serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 900.0));

    press(&mut rt, "list keys.shortcuts Super + Y › Remove");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, 1, "keys.remove_shortcut", &json!({"keys": "Super + Y"}));

    press(&mut rt, "list keys.shortcuts Super + Y button 0");
    write(&mut rt, "shift+win+n");
    key(&mut rt, Key::Enter);
    let changed = json!({"was": "Super + Y", "keys": "shift+win+n", "name": "Notes", "command": "foot nvim"});
    sent(&mut rt, 2, "keys.change_shortcut", &changed);

    press(&mut rt, "keys.add_shortcut button");
    for text in ["super f7", "Files", "nautilus"] {
        write(&mut rt, text);
        key(&mut rt, Key::Tab);
    }
    press(&mut rt, "dialog-accept");
    sent(&mut rt, 3, "keys.add_shortcut", &json!({"keys": "super f7", "name": "Files", "command": "nautilus"}));
}

/// Only one's own sequences of the Compose key have buttons.
#[test]
fn a_compose_sequence_is_added_changed_and_removed() {
    let mut s = machine(Hub::Input);
    let rows = json!({"state": "ok", "at": 1, "rows": [
        {"keys": "Space n", "text": "Ann", "own": true}, {"keys": "m s", "text": "😄", "own": false},
    ]});
    s.feed.put("input.compose", serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 3000.0));
    assert!(rt.find("list input.compose Space n more").is_some());
    assert!(rt.find("list input.compose m s button 0").is_none());
    let said = texts(&rt);
    let at = |what: &str| said.iter().position(|text| text == what).unwrap_or_else(|| panic!("{what}: {said:?}"));
    assert!(["Added sequences", "Ann", "Other sequences", "😄"].map(at).is_sorted());
    for (does, told) in [("omarchy", "Press the Compose key first"), ("escape", "If you have no Compose key yet")] {
        rt.state.feed.put("input.caps_lock", value(does));
        settle(&mut rt);
        let notes: Vec<_> =
            texts(&rt).into_iter().filter(|t| t.contains("Compose key") && !t.contains("turns")).collect();
        assert!(notes.len() == 1 && notes[0].starts_with(told), "{notes:?}");
    }

    press(&mut rt, "list input.compose Space n button 0");
    key(&mut rt, Key::Tab);
    write(&mut rt, "Anna");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, 1, "input.change_compose", &json!({"was": "Space n", "keys": "Space n", "text": "Anna"}));

    press(&mut rt, "list input.compose Space n › Remove");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, 2, "input.remove_compose", &json!({"keys": "Space n"}));

    press(&mut rt, "input.add_compose button");
    // Whether they are free is told as they are typed, and not of the first key, which begins many.
    for (typed, told) in [
        ("m", None),
        ("ms", Some("The keys m s already type 😄.")),
        ("SPACE n x", Some("The keys overlap with Space n, which type Ann.")),
        ("M s", None),
        ("omw", None),
    ] {
        for _ in 0..12 {
            key(&mut rt, Key::Backspace);
        }
        write(&mut rt, typed);
        let said = texts(&rt).into_iter().find(|t| t.starts_with("The keys"));
        assert_eq!(said.as_deref(), told, "{typed}");
    }
    key(&mut rt, Key::Tab);
    write(&mut rt, "On my way");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, 3, "input.add_compose", &json!({"keys": "omw", "text": "On my way"}));
}

#[test]
fn a_reminder_is_canceled() {
    let mut rt = app(machine(Hub::Notifications), (1040.0, 900.0));
    let unit = "omarchy-reminder-5m-1798170000";
    press(&mut rt, &format!("list notifications.reminders {unit} button 0"));
    let sent = asked(&rt);
    assert_eq!((&sent["key"], &sent["value"]["unit"]), (&json!("notifications.cancel_reminder"), &json!(unit)));
}

#[test]
fn a_variable_is_added_changed_and_removed() {
    let mut s = machine(Hub::Environment);
    let own = json!({"state": "ok", "at": 1, "rows": [
        {"name": "EDITOR", "value": "vim", "mine": true, "secret": false},
        {"name": "PAGER", "value": "less", "mine": false, "secret": false},
    ]});
    s.feed.put("environment.variables", serde_json::from_value(own).unwrap());
    let mut rt = app(s, (1040.0, 900.0));

    press(&mut rt, "list environment.variables EDITOR › Remove");
    // Hyprland goes on giving it to programs, and what is said mustn't promise more.
    assert!(texts(&rt).iter().any(|t| plain(t).contains("until you log in again")), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    sent(&mut rt, 1, "environment.remove", &json!({"name": "EDITOR"}));

    press(&mut rt, "list environment.variables EDITOR button 0");
    write(&mut rt, "nano");
    key(&mut rt, Key::Enter);
    sent(&mut rt, 2, "environment.set", &json!({"name": "EDITOR", "value": "nano"}));

    press(&mut rt, "environment.set button");
    write(&mut rt, "FOO");
    key(&mut rt, Key::Tab);
    write(&mut rt, "most");
    key(&mut rt, Key::Enter);
    sent(&mut rt, 3, "environment.set", &json!({"name": "FOO", "value": "most"}));
}

/// One that atmosd refuses leaves the dialog with what was typed.
#[test]
fn a_web_app_is_added() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 900.0));
    press(&mut rt, "apps.add_web button");
    write(&mut rt, "Mail");
    key(&mut rt, Key::Tab);
    write(&mut rt, "example.com");
    key(&mut rt, Key::Enter);
    let added = asked(&rt);
    assert_eq!((&added["key"], &added["value"]["name"]), (&json!("apps.add_web"), &json!("Mail")));
    rt.state.feed.answer(1_000_001, Err(("there is already an app called Mail", "name").into()));
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t == "There is already an app called Mail."), "{:?}", texts(&rt));
    assert_eq!(rt.state.typed("dialog-name"), "Mail");
}

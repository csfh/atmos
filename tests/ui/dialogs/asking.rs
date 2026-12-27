//! Dialogs that ask before something is done.

use crate::{app, asked, key, machine, plain, press, reading, rect_of, refusal, settle, single, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::{Value as Json, json};

/// "Remove Firefox?" would be about the browser, and not about the keys that open it.
#[test]
fn a_question_says_what_kind_of_thing_it_is_about() {
    let shortcut = |id: &str, keys: &str| json!({"id": id, "keys": keys, "does": "Firefox", "also": "", "own": true, "command": "firefox"});
    let mut s = machine(Hub::Keybindings);
    let had = s.metrics.get(Metric::KeysShortcuts).rows[0].clone();
    // With whatever else a row of it has.
    let rows: Vec<_> = [shortcut("a", "Super + F"), shortcut("b", "Super + G")]
        .into_iter()
        .map(|own| {
            let mut row = had.as_object().unwrap().clone();
            row.extend(own.as_object().unwrap().clone());
            serde_json::Value::Object(row)
        })
        .collect();
    s.metrics.put(Metric::KeysShortcuts, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 3000.0));
    let title = |rt: &mut Runtime<AppState>, button: &str| {
        press(rt, button);
        let Some(Overlay::Dialog(dialog)) = rt.state.overlay.take() else { panic!("{button} asks nothing") };
        rt.invalidate();
        settle(rt);
        dialog.title
    };
    let own: Vec<_> = rt.elements().iter().filter_map(|e| e.key.as_deref().map(String::from)).collect();
    let own: Vec<_> =
        own.into_iter().filter(|key| key.starts_with("list keys.shortcuts") && key.contains(" button ")).collect();
    let asides = own.iter().map(|key| key.rsplit_once(" button ").unwrap().0.to_string() + " › Remove");
    let own: Vec<_> = own.iter().cloned().chain(asides).collect();
    let said: Vec<_> = own.iter().map(|key| title(&mut rt, key)).collect();
    assert!(said.iter().any(|s| s.starts_with("Change the shortcut for Firefox")), "{said:?}");
    assert!(said.iter().any(|s| s.starts_with("Remove the shortcut for Firefox") && s.ends_with('?')), "{said:?}");
    let mut each = said.clone();
    each.sort();
    each.dedup();
    assert_eq!(each.len(), said.len(), "two are asked about alike: {said:?}");

    let mut rt = app(machine(Hub::Environment), (1040.0, 3000.0));
    let asks = title(&mut rt, "list environment.variables OMARCHY_SCREENSHOT_DIR › Remove");
    assert_eq!(asks, "Remove the variable OMARCHY_SCREENSHOT_DIR?");
}

/// It says so in words that go with what the field is called.
#[test]
fn what_is_missing_is_called_by_its_name() {
    for (hub, button, title, says) in [
        (Hub::Accounts, "accounts.git_name button", "Change Git name", "Enter a Git name."),
        (Hub::Notifications, "notifications.add_reminder button", "Add a reminder", "Enter a time."),
        (Hub::Input, "input.add_compose button", "Add a sequence", "Enter the keys."),
    ] {
        let mut s = machine(hub);
        s.metrics.put(Metric::AccountsGitName, single(State::Ok, Value::Text(String::new())));
        let mut rt = app(s, (1040.0, 3000.0));
        press(&mut rt, button);
        press(&mut rt, "dialog-accept");
        let all: Vec<_> = texts(&rt).iter().map(|text| plain(text)).collect();
        for what in [title, says] {
            assert!(all.iter().any(|text| text == what), "{what}: {all:?}");
        }
    }
}

#[test]
fn a_dialog_asks_for_what_is_missing() {
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).contains(&what.into());
    let mut rt = app(machine(Hub::Profiles), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "profiles.save button");
    assert!(matches!(rt.state.overlay, Some(Overlay::Dialog(_))));
    assert!(!says(&rt, "Enter a name."), "it complains before anything was done");
    press(&mut rt, "dialog-accept");
    assert!(rt.state.overlay.is_some() && rt.state.metrics.unsent.is_empty(), "it went on without a name");
    assert!(says(&rt, "Enter a name."));
    // The field has the keyboard, and typing takes the message away.
    write(&mut rt, "Evening!");
    assert!(!says(&rt, "Enter a name."));
    key(&mut rt, Key::Enter);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.save", "value": {"name": "Evening!"}}));
    assert!(rt.state.overlay.is_some() && says(&rt, "Working…"));

    // What atmosd refuses can be put right.
    let reason = "a name can have up to 40 letters, digits, spaces, and dashes";
    rt.state.metrics.answer(1_000_001, Err(refusal(reason, "name")));
    rt.invalidate();
    settle(&mut rt);
    let shown = "A name can have up to 40 letters, digits, spaces, and dashes.";
    assert!(says(&rt, shown) && !says(&rt, "Working…"));
    assert_eq!(rt.state.typed("dialog-name"), "Evening!");
    key(&mut rt, Key::Backspace);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.save", "value": {"name": "Evening"}}));
    rt.state.metrics.answer(1_000_002, Ok(Default::default()));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.typed("dialog-name").is_empty());

    // Without waiting for it, too.
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Dusk");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    press(&mut rt, "dialog-cancel");
    assert!(rt.state.overlay.is_none() && rt.state.typed("dialog-name").is_empty());
    rt.state.metrics.answer(1_000_003, Err("the disk is full".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.toasts.all.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["the disk is full"]);

    // One that is there already has a row, which tells it.
    rt.state.toasts.all.clear();
    rt.state.metrics.unsent.clear();
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Night");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    press(&mut rt, "dialog-cancel");
    rt.state.metrics.answer(1_000_004, Err("the disk is full".into()));
    rt.invalidate();
    settle(&mut rt);
    let row = rect_of(&rt, "/list profiles.saved Night");
    let told = rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("The disk is full.")).map(|e| e.rect);
    let told: Vec<_> = told.collect();
    assert!(told.len() == 1 && told[0][1] >= row[1] && told[0][1] < row[1] + row[3], "{told:?} in {row:?}");
    assert!(rt.state.toasts.all.is_empty());
}

/// What takes something away asks in red, on a page as in a list, and says once what it is.
#[test]
fn a_confirmation_names_what_it_takes_away() {
    let asks = |hub, open: &str| {
        let mut s = machine(hub);
        let set_up: Reading =
            serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": "Set up"}})).unwrap();
        s.metrics.put(Metric::SecurityFingerprint, set_up);
        let mut rt = app(s, (1040.0, 1400.0));
        press(&mut rt, open);
        match &rt.state.overlay {
            Some(Overlay::Dialog(dialog)) => (dialog.title.clone(), dialog.danger),
            other => panic!("{open} opened {other:?}"),
        }
    };
    let fingerprint = "security.remove_fingerprint button";
    assert_eq!(asks(Hub::Security, fingerprint), ("Remove the fingerprint?".into(), true));
    assert_eq!(asks(Hub::Profiles, "profiles.save button"), ("Save the current settings".into(), false));
}

/// A press beside a dialog closes it only when nothing is lost by that. Escape always does.
#[test]
fn a_press_outside_loses_nothing() {
    let outside = |rt: &mut Runtime<AppState>| {
        rt.pointer_down(20.0, 700.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(20.0, 700.0);
        settle(rt);
        rt.state.overlay.is_none()
    };
    let escape = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Escape);
        settle(rt);
        rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty()
    };
    let open = |hub, button: &str| {
        let mut rt = app(machine(hub), (1040.0, 720.0));
        press(&mut rt, button);
        assert!(rt.state.overlay.is_some(), "{button}");
        rt
    };
    // A form as it was opened, empty or with what is there.
    for (hub, button) in [(Hub::Network, "network.wifi_join button"), (Hub::System, "system.hostname button")] {
        assert!(outside(&mut open(hub, button)), "{button}");
        let mut rt = open(hub, button);
        write(&mut rt, "x");
        assert!(!outside(&mut rt), "{button}: what was typed is lost");
        assert_eq!(rt.state.form.fields.values().filter(|edit| edit.text == "x").count(), 1);
        assert!(escape(&mut rt), "{button}");
    }
    // A question.
    let mut rt = open(Hub::Profiles, "list profiles.saved Night › Remove");
    assert!(!outside(&mut rt) && escape(&mut rt));
    // A menu.
    let mut rt = open(Hub::Sound, "audio.output-trigger");
    assert!(outside(&mut rt));
}

/// What ends the session asks first, whatever it is.
#[test]
fn a_session_does_not_end_by_a_slip() {
    let cases = [
        ("power.log_out", "Log out?", "Log out"),
        ("power.restart", "Restart the machine?", "Restart"),
        ("power.shut_down", "Shut down the machine?", "Shut down"),
    ];
    for (action, title, button) in cases {
        let mut rt = app(machine(Hub::Power), (1040.0, 1400.0));
        press(&mut rt, &format!("{action} button"));
        let Some(Overlay::Dialog(dialog)) = &rt.state.overlay else { panic!("{action} didn't ask") };
        assert_eq!((dialog.title.as_str(), dialog.button.as_str()), (title, button));
        assert!(dialog.danger && dialog.body.contains("saved"), "{}", dialog.body);
        assert!(rt.state.metrics.unsent.is_empty(), "{action} didn't wait for the answer");
        // Escape is no.
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "{action}");
    }
}

/// A dialog says what it is about to do, or which setting it is for, once.
#[test]
fn dialogs_say_what_they_are_for() {
    let said = |hub, button: &str| {
        let mut rt = app(machine(hub), (1040.0, 1400.0));
        press(&mut rt, button);
        let words = rt
            .elements()
            .into_iter()
            .filter(|e| e.path.contains("/dialog/body-area/body/held/"))
            .filter_map(|e| e.text);
        let words = words.collect::<Vec<_>>().join("|").replace('\u{a0}', " ");
        let field = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.label).unwrap_or_default();
        (words, field)
    };
    let name = said(Hub::Accounts, "accounts.full_name button");
    assert_eq!(name.1, "Full name");
    assert!(
        name.0.starts_with("Change full name|Asks for your password.|") && !name.0.contains("New value"),
        "{name:?}"
    );
    let host = said(Hub::System, "system.hostname button");
    assert!(host.0.starts_with("Change hostname|") && host.1 == "Hostname", "{host:?}");
    let profile = said(Hub::Profiles, "list profiles.saved Night › Remove");
    assert!(profile.0.starts_with("Remove the profile Night?|The profile is deleted."), "{profile:?}");
    let volume = said(Hub::Sound, "audio.microphone_volume type");
    assert!(
        volume.0.starts_with("Microphone volume|Type a value from 0% to 100%.") && volume.1 == "Microphone volume",
        "{volume:?}"
    );
    let mut rt = app(machine(Hub::Network), (1040.0, 2600.0));
    let joins =
        |e: &&rune::ElementInfo| e.path.contains("list network.wifi_networks") && e.text.as_deref() == Some("Connect");
    let [x, y, w, h] = rt.elements().iter().find(joins).unwrap().rect;
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(
        matches!(&rt.state.overlay, Some(Overlay::Dialog(dialog)) if dialog.title.starts_with("Connect to ") && dialog.body == "Enter the password of this network.")
    );
    let join = said(Hub::Network, "network.wifi_join button");
    let hint = "Use this for a network that hides its name.";
    assert!(join.0.starts_with(&format!("Connect to another network|{hint}|Name|")) && join.1 == "Name", "{join:?}");
    // Whatever asks for something says what for, and nothing of what is on the page behind it.
    let variable = said(Hub::Environment, "environment.set button");
    let hint = "Applies to programs you open from now on.";
    assert!(variable.0.starts_with(&format!("Add a variable|{hint}|Name|")), "{variable:?}");
    let runs = Hub::ALL.iter().flat_map(|&hub| atmos::pages::of(hub)).flat_map(|section| section.items);
    for run in runs.flat_map(|item| item.runs()).filter(|run| !run.fields.is_empty()) {
        assert!(run.button().tells.ends_with('.'), "{} doesn't say what it does", run.label);
    }
}

/// What only asks whether to go on is announced as an alert, with what it says, and starts on Cancel.
/// What asks for something is a dialog, and starts in its field.
#[test]
fn a_confirmation_is_announced_as_an_alert() {
    fn find<'a>(node: &'a Json, key: &str) -> Option<&'a Json> {
        if node["key"] == key {
            return Some(node);
        }
        node["children"].as_array()?.iter().find_map(|child| find(child, key))
    }
    for (hub, opener, role, first) in [
        (Hub::Power, "power.shut_down button", "alert-dialog", "dialog-cancel"),
        (Hub::System, "system.hostname button", "dialog", "dialog-value"),
    ] {
        let mut rt = app(machine(hub), (1040.0, 1200.0));
        press(&mut rt, opener);
        settle(&mut rt);
        let Some(Overlay::Dialog(asks)) = rt.state.overlay.clone() else { panic!("{opener} asks nothing") };
        let tree = rt.accessibility_json();
        let panel = find(&tree, "dialog").unwrap();
        assert_eq!((panel["role"].as_str(), panel["name"].as_str()), (Some(role), Some(&*asks.title)), "{panel}");
        assert_eq!(panel["description"].as_str().unwrap_or_default(), asks.body);
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap();
        assert_eq!(focused.to_string(), first);
    }
}

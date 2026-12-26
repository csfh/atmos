//! Taking back what was done to a row of a list.

use crate::{app, asked, key, machine, plain, press, settle, single, texts, write};
use atmos::metrics::{Action, Call, Metric, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// Adding, changing and removing a shortcut can be taken back, however its keys were typed.
#[test]
fn a_shortcut_is_taken_back() {
    let mut s = machine(Hub::Keybindings);
    let rows = json!({"state": "ok", "at": 1, "rows": [
        {"id": "Super + Y", "keys": "Super + Y", "does": "Notes", "also": "", "command": "foot nvim"},
    ]});
    s.metrics.put(Metric::KeysShortcuts, serde_json::from_value(rows).unwrap());
    let asked = |rt: &mut Runtime<AppState>| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        assert_eq!(all.len(), 1, "{all:?}");
        (all[0]["key"].as_str().unwrap().to_string(), all[0]["value"].clone())
    };
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let mut id = 1_000_000;
    let mut goes = |rt: &mut Runtime<AppState>| {
        id += 1;
        rt.state.metrics.answer(id, Ok(String::new()));
        rt.invalidate();
        settle(rt);
    };
    let has = |rt: &Runtime<AppState>, said: &str| texts(rt).iter().any(|t| t == said);
    let add = |keys: &str, name: &str, command: &str| {
        ("keys.add_shortcut".to_string(), json!({"keys": keys, "name": name, "command": command}))
    };
    let change = |was: &str, keys: &str, command: &str| {
        let value = json!({"was": was, "keys": keys, "name": "Notes", "command": command});
        ("keys.change_shortcut".to_string(), value)
    };
    let remove = |keys: &str| ("keys.remove_shortcut".to_string(), json!({"keys": keys}));

    press(&mut rt, "list keys.shortcuts Super + Y › Remove");
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), remove("Super + Y"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), add("Super + Y", "Notes", "foot nvim"));
    goes(&mut rt);
    assert!(has(&rt, "The shortcut “Notes” is added again"), "{:?}", texts(&rt));

    press(&mut rt, "list keys.shortcuts Super + Y button 0");
    write(&mut rt, "shift+win+n");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), change("Super + Y", "shift+win+n", "foot nvim"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), change("Super + Shift + N", "Super + Y", "foot nvim"));
    goes(&mut rt);
    press(&mut rt, "make-again");
    assert_eq!(asked(&mut rt), change("Super + Y", "shift+win+n", "foot nvim"));
    goes(&mut rt);

    press(&mut rt, "keys.add_shortcut button");
    for text in ["super f7", "Files", "nautilus"] {
        write(&mut rt, text);
        key(&mut rt, Key::Tab);
    }
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), add("super f7", "Files", "nautilus"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), remove("Super + F7"));
    goes(&mut rt);
    assert!(has(&rt, "The shortcut “Files” is removed"), "{:?}", texts(&rt));
}

/// A sequence of the Compose key goes back as well. Only one's own have buttons.
#[test]
fn a_compose_sequence_is_taken_back() {
    let mut s = machine(Hub::Input);
    let rows = json!({"state": "ok", "at": 1, "rows": [
        {"keys": "Space n", "text": "Ann", "own": true}, {"keys": "m s", "text": "😄", "own": false},
    ]});
    s.metrics.put(Metric::InputCompose, serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 3000.0));
    rt.poll = Some(atmos::live::poll);
    let mut id = 1_000_000;
    let mut sent = |rt: &mut Runtime<AppState>, action: &str, value: serde_json::Value| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        assert_eq!(all, [json!({"op": "actions.run", "key": action, "value": value, "id": all[0]["id"]})]);
        id += 1;
        rt.state.metrics.answer(id, Ok(String::new()));
        rt.invalidate();
        settle(rt);
    };
    assert!(rt.find("list input.compose Space n more").is_some());
    assert!(rt.find("list input.compose m s button 0").is_none());
    let said = texts(&rt);
    let at = |what: &str| said.iter().position(|text| text == what).unwrap_or_else(|| panic!("{what}: {said:?}"));
    assert!(["Added sequences", "Ann", "Other sequences", "😄"].map(at).is_sorted());
    for (does, told) in [("omarchy", "Press the Compose key first"), ("escape", "If you have no Compose key yet")] {
        rt.state.metrics.put(Metric::InputCapsLock, single(State::Ok, Value::Text(does.into())));
        rt.invalidate();
        settle(&mut rt);
        let notes: Vec<_> =
            texts(&rt).into_iter().filter(|t| t.contains("Compose key") && !t.contains("turns")).collect();
        assert!(notes.len() == 1 && notes[0].starts_with(told), "{notes:?}");
    }

    press(&mut rt, "list input.compose Space n button 0");
    assert!(!rt.state.followed_metrics().contains(&Metric::KeysShortcuts));
    key(&mut rt, Key::Tab);
    write(&mut rt, "Anna");
    press(&mut rt, "dialog-accept");
    let change = |was: &str, text: &str| json!({"was": was, "keys": "Space n", "text": text});
    sent(&mut rt, "input.change_compose", change("Space n", "Anna"));
    press(&mut rt, "take-back");
    let mut back = change("Space n", "Ann");
    back["over"] = json!(true);
    sent(&mut rt, "input.change_compose", back);

    press(&mut rt, "list input.compose Space n › Remove");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, "input.remove_compose", json!({"keys": "Space n"}));
    press(&mut rt, "take-back");
    sent(&mut rt, "input.add_compose", json!({"keys": "Space n", "text": "Ann", "over": true}));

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
    sent(&mut rt, "input.add_compose", json!({"keys": "omw", "text": "On my way"}));
    press(&mut rt, "take-back");
    sent(&mut rt, "input.remove_compose", json!({"keys": "omw"}));
}

/// A reminder that was canceled comes back with its message and for its own time.
#[test]
fn a_canceled_reminder_is_taken_back() {
    let mut rt = app(machine(Hub::Notifications), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let sent = |rt: &mut Runtime<AppState>, action: &str, value: Json| {
        assert_eq!(asked(rt), json!({"op": "actions.run", "key": action, "value": value}));
    };
    let unit = "omarchy-reminder-5m-1798170000";
    let cancel = json!({"unit": unit, "message": "Check the oven", "at": 1_798_170_300_000.0});
    press(&mut rt, &format!("list notifications.reminders {unit} button 0"));
    sent(&mut rt, "notifications.cancel_reminder", cancel.clone());
    press(&mut rt, "take-back");
    sent(&mut rt, "notifications.add_reminder", json!({"time": "@1798170300", "message": "Check the oven"}));
    press(&mut rt, "make-again");
    sent(&mut rt, "notifications.cancel_reminder", cancel);
}

/// Adding, changing and removing a variable can be taken back, and leaves what was changed before.
#[test]
fn a_variable_is_taken_back() {
    let mut s = machine(Hub::Environment);
    let own = json!({"state": "ok", "at": 1, "rows": [
        {"name": "EDITOR", "value": "vim", "mine": true, "secret": false},
        {"name": "PAGER", "value": "less", "mine": false, "secret": false},
    ]});
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(own).unwrap());
    let set = |name: &str, value: &str| ("environment.set".to_string(), json!({"name": name, "value": value}));
    let remove = |name: &str| ("environment.remove".to_string(), json!({"name": name}));
    let asked = |rt: &mut Runtime<AppState>| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        assert_eq!(all.len(), 1, "{all:?}");
        (all[0]["key"].as_str().unwrap().to_string(), all[0]["value"].clone())
    };
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let mut id = 1_000_000;
    let mut goes = |rt: &mut Runtime<AppState>| {
        id += 1;
        rt.state.metrics.answer(id, Ok("Applies to programs you open from now on.".into()));
        rt.invalidate();
        settle(rt);
    };
    let has = |rt: &Runtime<AppState>, said: &str| texts(rt).iter().any(|t| t == said);
    // Something else, which can still be taken back in the end.
    let firewall = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap_or_default();
    rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!firewall));
    asked(&mut rt);
    goes(&mut rt);

    press(&mut rt, "list environment.variables EDITOR › Remove");
    // Hyprland goes on giving it to programs, and what is said mustn't promise more.
    assert!(texts(&rt).iter().any(|t| plain(t).contains("until you log in again")), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), remove("EDITOR"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), set("EDITOR", "vim"));
    goes(&mut rt);
    assert!(has(&rt, "EDITOR is “vim” again"), "{:?}", texts(&rt));
    press(&mut rt, "make-again");
    assert_eq!(asked(&mut rt), remove("EDITOR"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    asked(&mut rt);
    goes(&mut rt);

    press(&mut rt, "list environment.variables EDITOR button 0");
    write(&mut rt, "nano");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), set("EDITOR", "nano"));
    goes(&mut rt);
    settle(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), set("EDITOR", "vim"));
    goes(&mut rt);

    // A new one, and one that covers what isn't theirs.
    for name in ["FOO", "PAGER"] {
        press(&mut rt, "environment.set button");
        write(&mut rt, name);
        key(&mut rt, Key::Tab);
        write(&mut rt, "most");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt), set(name, "most"));
        goes(&mut rt);
        settle(&mut rt);
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt), remove(name));
        goes(&mut rt);
        assert!(has(&rt, &format!("{name} is removed the next time you log in")), "{:?}", texts(&rt));
    }
    let left = rt.elements().iter().find(|e| e.key.as_deref() == Some("take-back")).and_then(|e| e.label.clone());
    assert_eq!(left.as_deref(), Some("Undo: Firewall"));
}

/// Taking back a web app uninstalls it, and never another app that had the name before.
#[test]
fn a_web_app_is_taken_back() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let mut id = 1_000_000;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        id += 1;
        rt.state.metrics.answer(id, how);
        rt.invalidate();
        settle(rt);
    };
    let add = |rt: &mut Runtime<AppState>, name: &str| {
        press(rt, "apps.add_web button");
        write(rt, name);
        key(rt, Key::Tab);
        write(rt, "example.com");
        key(rt, Key::Enter);
        asked(rt)
    };
    let undo = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.key.as_deref() == Some("take-back")).and_then(|e| e.label.clone())
    };
    let uninstall = json!({"op": "actions.run", "key": "apps.uninstall", "value": {"id": "Zoo"}});
    let added = add(&mut rt, "Zoo");
    answer(&mut rt, Ok(String::new()));
    assert_eq!(undo(&rt).as_deref(), Some("Undo: Zoo"));
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), uninstall);
    answer(&mut rt, Ok(String::new()));
    assert!(texts(&rt).iter().any(|t| t == "Zoo is uninstalled"), "{:?}", texts(&rt));
    press(&mut rt, "make-again");
    assert_eq!(asked(&mut rt), added);
    answer(&mut rt, Ok(String::new()));

    // Uninstalled by hand there is nothing left to take back.
    let call = Call::new(Action::AppsUninstall).with("id", "Zoo");
    rt.state.run(&call);
    assert!(rt.state.next_over(false).is_none());
    assert_eq!(asked(&mut rt), uninstall);
    answer(&mut rt, Ok(String::new()));

    // Before atmosd has refused it, too, there is no way to uninstall what was there.
    for name in ["Firefox", "firefox", "Mail"] {
        add(&mut rt, name);
        assert!(rt.state.next_over(false).is_none(), "{name}");
        answer(&mut rt, Err(format!("there is already an app called {name}")));
        assert!(rt.state.next_over(false).is_none(), "{name}");
        press(&mut rt, "dialog-cancel");
    }
}

/// The switch of a row is taken back too, whatever its page is, and doesn't make older changes forgotten.
#[test]
fn a_switch_of_a_row_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>, shift: bool| {
        rt.state.metrics.unsent.clear();
        let mods = Mods { ctrl: true, cmd: true, shift, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        all.iter().map(|body| (body["key"].clone(), body["value"].clone())).collect::<Vec<_>>()
    };
    let service = |on: bool| json!({"name": "a.service", "about": "", "state": "running", "running": true, "failed": false, "at_start": on, "can_enable": true});
    let cases = [
        (
            Hub::Applications,
            Metric::AppsStartup,
            json!({"id": "a", "name": "Firefox", "command": "", "icon": "", "on": true}),
            [
                ("apps.set_startup", json!({"id": "a", "on": false})),
                ("apps.set_startup", json!({"id": "a", "on": true})),
            ],
            "“Starts at login” is on again for Firefox",
        ),
        (
            Hub::Network,
            Metric::NetworkVpns,
            json!({"id": "0a", "name": "Work", "kind": "VPN", "on": false}),
            [("network.vpn", json!({"id": "0a", "on": true})), ("network.vpn", json!({"id": "0a", "on": false}))],
            "“Connected” is off again for Work",
        ),
        (
            Hub::Hooks,
            Metric::HooksScripts,
            json!({"path": "font-set.d/show.sample", "name": "show", "event": "font-set", "on": false}),
            [
                ("hooks.set", json!({"path": "font-set.d/show.sample", "on": true})),
                ("hooks.set", json!({"path": "font-set.d/show", "on": false})),
            ],
            "“Runs” is off again for Show",
        ),
        (
            Hub::Hooks,
            Metric::HooksScripts,
            json!({"path": "theme-set", "name": "theme-set", "event": "theme-set", "on": true}),
            [
                ("hooks.set", json!({"path": "theme-set", "on": false})),
                ("hooks.set", json!({"path": "theme-set.sample", "on": true})),
            ],
            "“Runs” is on again for Theme set",
        ),
        (
            Hub::Services,
            Metric::ServicesUser,
            service(true),
            [
                ("services.disable", json!({"name": "a.service", "user": true})),
                ("services.enable", json!({"name": "a.service", "user": true})),
            ],
            "“Starts at login” is on again for a",
        ),
    ];
    for (hub, table, row, [there, back], said) in cases {
        let mut rt = app(machine(hub), (1040.0, 2600.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.state.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(true)));
        rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(false));
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.state.metrics.put(table, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
        rt.invalidate();
        settle(&mut rt);
        rt.state.metrics.unsent.clear();
        let list = format!("list {}", table.name());
        let all = rt.elements();
        let found = all.iter().find(|e| e.role == "switch" && e.path.contains(&list));
        let [x, y, w, h] = found.unwrap_or_else(|| panic!("no switch in {list}")).rect;
        rt.pointer_move(x + w - 20.0, y + h / 2.0);
        rt.pointer_down(x + w - 20.0, y + h / 2.0);
        rt.pointer_up(x + w - 20.0, y + h / 2.0);
        settle(&mut rt);
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": there.0, "value": there.1}));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));

        let sent = |(key, value): &(&str, Json)| vec![(json!(key), value.clone())];
        rt.state.open(Hub::Power);
        assert_eq!(undo(&mut rt, false), sent(&back));
        rt.state.metrics.answer(1_000_003, Ok(String::new()));
        rt.state.tell(1.0);
        assert_eq!(rt.state.toasts.iter().map(|t| (t.hub, t.text.as_str())).collect::<Vec<_>>(), [(hub, said)]);
        assert_eq!(undo(&mut rt, true), sent(&there), "it can be made again");
        rt.state.metrics.answer(1_000_004, Ok(String::new()));
        rt.state.tell(1.0);
        assert_eq!(rt.state.toasts.len(), 1, "only how it is now: {:?}", rt.state.toasts);
        // One that fails is still to be taken back.
        assert_eq!(undo(&mut rt, false), sent(&back));
        rt.state.metrics.answer(1_000_005, Err("no".into()));
        assert_eq!(undo(&mut rt, false), sent(&back));
        rt.state.metrics.answer(1_000_006, Ok(String::new()));
        assert_eq!(undo(&mut rt, false), [(json!("displays.night_light"), json!(true))], "what was before it");
    }
}

/// All that a profile or a settings file changes is taken back at once, and made again. What was changed before it
/// isn't taken back in its place.
#[test]
fn a_profile_and_a_file_are_taken_back() {
    for (hub, of) in [(Hub::Profiles, "profile Night"), (Hub::Omafile, "file omafile.md")] {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        let mut answered = 0;
        let mut answer = |rt: &mut Runtime<AppState>, said: &str| {
            answered += 1;
            rt.state.metrics.answer(1_000_000 + answered, Ok(said.into()));
            rt.invalidate();
            settle(rt);
        };
        let ctrl_z = |rt: &mut Runtime<AppState>, shift: bool| {
            rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, shift, ..Mods::default() } });
            settle(rt);
        };
        rt.state.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(true)));
        rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(false));
        asked(&mut rt);
        answer(&mut rt, "");
        if hub == Hub::Profiles {
            press(&mut rt, "list profiles.saved Night button 0");
        } else {
            press(&mut rt, "omafile.use button");
            rt.resolve_file_dialog(Some("/data/omafile.md".into())).unwrap();
            settle(&mut rt);
            asked(&mut rt);
            answer(&mut rt, "windows.border");
            press(&mut rt, "dialog-accept");
        }
        let used = asked(&mut rt);
        let name = used["value"]["as"].as_str().unwrap_or_else(|| panic!("{used}")).to_string();
        answer(&mut rt, "2 settings changed.");
        let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
        assert!(says(&rt, "2 settings changed."), "{:?}", texts(&rt));
        let undo = rt.elements().into_iter().find(|e| e.path.ends_with("/take-back")).and_then(|e| e.label);
        assert_eq!(undo.unwrap(), format!("Undo: {}{}", of[..1].to_uppercase(), &of[1..]));

        ctrl_z(&mut rt, false);
        let restore = json!({"op": "actions.run", "key": "profiles.restore", "value": {"as": name}});
        assert_eq!(asked(&mut rt), restore);
        answer(&mut rt, "2 settings changed.");
        let back = format!("Your settings are back to how they were before you used the {of}");
        assert_eq!(rt.state.toasts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), [&back]);
        assert!(!says(&rt, "2 settings changed."), "its row says what isn't so any more");
        let title = if hub == Hub::Omafile { "Load settings from a file" } else { "Profiles" };
        let titled = |rt: &Runtime<AppState>| {
            let about = rt.elements().into_iter().filter(|e| e.path.contains("/toast ") && e.path.ends_with("/about"));
            about.filter_map(|e| e.text).collect::<Vec<_>>()
        };
        assert_eq!(titled(&rt), [title]);

        ctrl_z(&mut rt, true);
        assert_eq!(asked(&mut rt), used, "the same again, by the same name");
        answer(&mut rt, "2 settings changed.");
        assert_eq!(titled(&rt), [title], "redoing is told as undoing is");
        // What couldn't be put back is told.
        ctrl_z(&mut rt, false);
        asked(&mut rt);
        answer(&mut rt, "1 setting changed. Couldn't change windows.border: the change had no effect.");
        let told = "1 setting changed. Couldn't change Border in Windows: the change had no effect.";
        assert!(rt.state.toasts.iter().any(|t| t.failed && t.text == told), "{:?}", rt.state.toasts);
        ctrl_z(&mut rt, false);
        assert_eq!(asked(&mut rt)["key"], "displays.night_light", "what was before it");
    }
}

//! Making changes, how they went, and taking them back.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use super::{
    announced, app, asked, key, machine, on_trial, plain, press, reading, rect_of, settle, single, spoken, texts, write,
};
use atmos::metrics::{Action, Call, Metric, Reading, State, Value};
use atmos::state::{Lever, Toast};
use atmos::{AppState, Hub};

/// A command in what went wrong is set apart too, wherever that is told. In a row it can be copied, so
/// nothing is put in between.
#[test]
fn code_in_a_failure_is_set_apart() {
    const WHY: &str = "Atmos needs this service to make changes. Use `atmos service stop` in a terminal";
    let told = "Atmos needs this service to make changes. Use atmos service stop in a terminal.";
    let shown = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().into_iter().find(|e| e.path.contains(key) && e.text.as_deref().is_some_and(|t| plain(t) == told))
    };
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    rt.state.metrics.set(Metric::BarVisible, Value::Flag(false));
    rt.state.metrics.answer(1_000_001, Err(WHY.into()));
    rt.state.know();
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(shown(&rt, "bar.visible").and_then(|e| e.text).as_deref(), Some(told));
    let read_out = rt.accessibility_json().to_string();
    assert!(read_out.contains(told) && !read_out.contains('`'), "{read_out}");

    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    rt.state.toasts =
        vec![Toast { key: "services.stop".into(), hub: Hub::Services, text: WHY.into(), failed: true, until: None }];
    rt.invalidate();
    settle(&mut rt);
    assert!(shown(&rt, "/toasts").is_some(), "{:?}", texts(&rt));
    assert!(!rt.accessibility_json().to_string().contains('`'));
}

#[test]
fn a_switch_asks_and_tells_how_it_went() {
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    let was = rt.state.metrics.flag(Metric::WindowsBlur).unwrap();
    press(&mut rt, "windows.blur");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "windows.blur", "value": !was}));
    // It shows the new value at once, and says that it is waiting.
    assert_eq!(rt.state.metrics.flag(Metric::WindowsBlur), Some(!was));
    assert!(texts(&rt).contains(&"Working…".into()));

    rt.state.metrics.answer(1_000_001, Err("Hyprland refused it".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.metrics.flag(Metric::WindowsBlur), Some(was));
    assert!(texts(&rt).contains(&"Hyprland refused it.".into()));
    press(&mut rt, "nav-home");
    assert_eq!(rt.state.metrics.work("windows.blur"), None);
}

/// Why something failed stays in its row when the button that was pressed goes with it, until something
/// else is done there.
#[test]
fn a_service_says_why_it_failed() {
    let table = |state: &str| -> Reading {
        let (running, failed) = (state == "running", state == "failed");
        let row = json!({"name": "a.service", "about": "", "state": state, "running": running,
            "failed": failed, "at_start": true, "can_enable": true});
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap()
    };
    let put = |rt: &mut Runtime<AppState>, state: &str| {
        rt.state.metrics.put(Metric::ServicesUser, table(state));
        rt.invalidate();
        settle(rt);
    };
    let says =
        |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "A did not start: its program ended with an error.");
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, table("running"));
    let mut rt = app(s, (1040.0, 1200.0));
    // The first button of its row: Restart, and Log and Start once it has failed.
    press(&mut rt, "list services.user a.service button 0");
    assert_eq!(asked(&mut rt)["key"], "services.restart");
    rt.state.metrics.answer(1_000_001, Err("a did not start: its program ended with an error".into()));
    put(&mut rt, "running");
    assert!(says(&rt));
    put(&mut rt, "failed");
    assert!(says(&rt), "why it failed is gone with the button");
    press(&mut rt, "list services.user a.service button 1");
    assert_eq!(asked(&mut rt)["key"], "services.start");
    assert!(!says(&rt), "it is no news any more");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    put(&mut rt, "running");
    assert!(!says(&rt), "it came back");
}

/// Readings that repeat the last don't draw the page, but what says how long ago something was
/// has to keep up.
#[test]
fn how_long_ago_a_change_was_keeps_up() {
    let drawn = |hub: Hub| {
        let mut s = machine(hub);
        let change = json!({"id": "1", "at": 1000.0, "name": "windows.blur", "now": "true"});
        s.metrics.put(Metric::AtmosChanges, Reading { rows: vec![change], ..reading(State::Ok, []) });
        let mut rt = app(s, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        // The dot at the top doesn't beat then.
        rt.state.away = true;
        settle(&mut rt);
        let before = rt.stats.commits;
        (0..90).for_each(|_| _ = rt.frame(1.0));
        rt.stats.commits - before
    };
    assert!((2..=4).contains(&drawn(Hub::Changes)), "{}", drawn(Hub::Changes));
    assert_eq!(drawn(Hub::Software), 0, "nothing there grows old");
}

/// A dialog that changes something starts from what is there, which typing replaces, and leaves it
/// alone when it wasn't changed: some changes ask for a password.
#[test]
fn a_change_starts_from_what_is_there() {
    let change = "list environment.variables OMARCHY_SCREENSHOT_DIR button 0";
    let variable = |value: &str| json!({"name": "OMARCHY_SCREENSHOT_DIR", "value": value});
    for (hub, button, had, sent) in [
        (Hub::System, "system.hostname button", "laptop", json!("desk")),
        (Hub::Accounts, "accounts.full_name button", "Some Body", json!("desk")),
        (Hub::Environment, change, "/home/user/Shots", variable("desk")),
    ] {
        let mut rt = app(machine(hub), (1040.0, 2400.0));
        press(&mut rt, button);
        assert_eq!(rt.state.typed("dialog-value"), had);
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "{button}: nothing was changed");

        press(&mut rt, button);
        write(&mut rt, "desk");
        assert_eq!(rt.state.typed("dialog-value"), "desk");
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(asked(&mut rt)["value"], sent, "{button}");
    }
    // Something new starts empty.
    let mut rt = app(machine(Hub::Environment), (1040.0, 2400.0));
    press(&mut rt, "environment.set button");
    assert!(rt.state.typed("dialog-name").is_empty() && rt.state.typed("dialog-value").is_empty());
}

/// What Git isn't told yet says so, starts from nothing, and goes back to that.
#[test]
fn a_name_for_git_is_set_and_taken_back() {
    let mut s = machine(Hub::Accounts);
    s.metrics.put(Metric::AccountsGitName, single(State::Ok, Value::Text(String::new())));
    let mut rt = app(s, (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().filter(|t| *t == what).count();
    assert_eq!(says(&rt, "Not set"), 1, "{:?}", texts(&rt));
    press(&mut rt, "accounts.git_name button");
    assert_eq!(rt.state.typed("dialog-value"), "");
    write(&mut rt, "Ann");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!("Ann"));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.metrics.put(Metric::AccountsGitName, single(State::Ok, Value::Text("Ann".into())));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!((says(&rt, "Not set"), says(&rt, "Ann")), (0, 1), "{:?}", texts(&rt));
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt)["value"], json!(""));
}

/// The weather goes by a place that one types, or by none, which is told as what it means.
#[test]
fn the_place_of_the_weather_may_be_left_empty() {
    let mut s = machine(Hub::Bar);
    s.metrics.put(Metric::BarWeatherLocation, single(State::Ok, Value::Text("Aarhus".into())));
    let mut rt = app(s, (1040.0, 3000.0));
    rt.poll = Some(atmos::live::poll);
    assert!(texts(&rt).contains(&"Aarhus".into()));
    press(&mut rt, "bar.weather_location button");
    assert_eq!(rt.state.typed("dialog-value"), "Aarhus");
    rt.state.field("dialog-value").text.clear();
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "bar.weather_location", "value": ""}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.metrics.put(Metric::BarWeatherLocation, single(State::Ok, Value::Text(String::new())));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.overlay.is_none());
    assert!(!texts(&rt).contains(&"Aarhus".into()));
    // Another text still has to be something.
    rt.state.ask_text(Metric::AccountsGitName, "Git name");
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "dialog-accept");
    assert!(rt.state.metrics.unsent.is_empty() && rt.state.overlay.is_some());
}

/// What Ctrl+Z does can be pressed too, in the bar at the top, which says what it would take back.
#[test]
fn a_change_can_be_taken_back_with_the_mouse() {
    let has = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.key.as_deref() == Some(key));
    let label = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone()).unwrap_or_default()
    };
    let answer = |rt: &mut Runtime<AppState>, id: u32| {
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    for w in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Security), (w, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        assert!(!has(&rt, "take-back") && !has(&rt, "make-again"), "nothing was changed yet");
        let beside = |rt: &Runtime<AppState>| ["/live", "/favorite", "/breadcrumb"].map(|key| rect_of(rt, key));
        let was_beside = beside(&rt);
        let was = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap();
        rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
        answer(&mut rt, 1);
        asked(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall");
        assert_eq!(label(&rt, "make-again"), "Redo");
        assert_eq!(beside(&rt), was_beside, "they moved");
        let place = rect_of(&rt, "/take-back");
        let [way, live] = [was_beside[2], was_beside[0]];
        assert!(place[0] > way[0] + way[2] && place[0] + 2.0 * place[2] <= live[0], "{place:?}");
        // Nothing is asked for by the one that has nothing to do.
        press(&mut rt, "make-again");
        assert!(rt.state.metrics.unsent.is_empty());

        // Also from a search, where the key would take back what was typed. In a narrow window that lies
        // over the page.
        if w > 1000.0 {
            rt.state.open_search();
        }
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt)["value"], json!(was));
        answer(&mut rt, 2);
        assert_eq!(rect_of(&rt, "/take-back"), place);
        assert_eq!((label(&rt, "take-back"), label(&rt, "make-again")), ("Undo".into(), "Redo: Firewall".into()));
        press(&mut rt, "make-again");
        assert_eq!(asked(&mut rt)["value"], json!(!was));
        answer(&mut rt, 3);
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall");

        // What is on trial has a way back of its own.
        on_trial(&mut rt.state);
        rt.invalidate();
        settle(&mut rt);
        assert!(!has(&rt, "take-back"));
    }
    // Of a list it says which row.
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    let call = atmos::metrics::Call::new(atmos::metrics::Action::HooksSet).with("path", "theme-set").with("on", false);
    rt.state.flip(&call, "Runs", "Theme set");
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(label(&rt, "take-back"), "Undo: Theme set");
}

/// The tip of the button goes when that has nothing left to do, and doesn't come back by itself.
#[test]
fn a_button_that_is_done_keeps_no_tip() {
    let mut rt = app(machine(Hub::Security), (1040.0, 900.0));
    let set = |rt: &mut Runtime<AppState>, metric: Metric, id: u32| {
        let on = rt.state.metrics.flag(metric).unwrap();
        rt.state.metrics.set(metric, Value::Flag(!on));
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        rt.invalidate();
        settle(rt);
    };
    let tip = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    set(&mut rt, Metric::SecurityFirewall, 1);
    set(&mut rt, Metric::SecuritySshServer, 2);
    let (x, y) = rt.find("take-back").unwrap();
    rt.pointer_move(x, y);
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    assert!(tip(&rt, "Undo: SSH server"), "{:?}", texts(&rt));
    press(&mut rt, "take-back");
    rt.state.metrics.answer(1_000_003, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(tip(&rt, "Undo: Firewall"), "it doesn't say what is next");
    press(&mut rt, "take-back");
    rt.state.metrics.answer(1_000_004, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.tip, None);
    let (x, y) = rt.find("make-again").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    press(&mut rt, "make-again");
    assert!(!tip(&rt, "Undo: Firewall"));
}

/// Taking back a switch by its entry in the log is the same as flipping it: it can be made again, and what
/// was changed before can still be taken back.
#[test]
fn the_log_takes_back_switches_like_their_rows() {
    let label = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone()).unwrap_or_default()
    };
    for (name, now, action, back, forth) in [
        ("hooks.set", "theme-set: On", "hooks.set", json!({"path": "theme-set", "on": false}), "Theme set"),
        ("agents.connect", "Agent: On", "agents.connect", json!({"id": "a", "on": false}), "Agent"),
    ] {
        let mut s = machine(Hub::Changes);
        let mut agents = s.metrics.get(Metric::AgentsInstalled).clone();
        agents.rows.truncate(1);
        for (of, value) in
            [("id", json!("a")), ("name", json!("Agent")), ("connected", json!(true)), ("can_connect", json!(true))]
        {
            agents.rows[0][of] = value;
        }
        s.metrics.put(Metric::AgentsInstalled, agents);
        let row = json!({"id": "1", "at": 1000, "name": name, "now": now});
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
        let firewall = s.metrics.flag(Metric::SecurityFirewall).unwrap();
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(!firewall));
        s.metrics.answer(1_000_001, Ok(String::new()));
        s.metrics.unsent.clear();
        let mut rt = app(s, (1040.0, 900.0));
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall");
        press(&mut rt, "list atmos.changes 1 button 0");
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": action, "value": back}));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), format!("Undo: {forth}"));
        press(&mut rt, "take-back");
        asked(&mut rt);
        rt.state.metrics.answer(1_000_003, Ok(String::new()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Undo: Firewall", "{name}: what was before it is gone");
        let toast = rt.state.toasts.last().unwrap();
        assert!(toast.hub != Hub::Changes && toast.text.ends_with(&format!("is on again for {forth}")), "{toast:?}");
    }
}

/// The same for a setting, which the log doesn't read. Its latest value stands there. Without that, a press on the
/// wrong row would lose what was chosen, as all that was tried in a row is one row.
#[test]
fn the_log_takes_back_settings_like_their_pages() {
    for known in [false, true] {
        let mut s = machine(Hub::Changes);
        let row = |id: u32, was: &str, now: &str| json!({"id": id.to_string(), "at": 1000 * id, "name": "capture.screenshot_format", "was": was, "now": now});
        let rows = vec![row(2, "jpg", "webp"), row(1, "png", "jpg")];
        s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
        let webp = serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": "webp"}})).unwrap();
        let read = if known { webp } else { Reading::default() };
        s.metrics.put(Metric::CaptureScreenshotFormat, read);
        let mut rt = app(s, (1040.0, 900.0));
        let label = |rt: &Runtime<AppState>, key: &str| {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .and_then(|e| e.label.clone())
                .unwrap_or_default()
        };
        press(&mut rt, "list atmos.changes 1 button 0");
        assert_eq!(asked(&mut rt)["value"], json!("png"));
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Undo: Screenshot format");
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt)["value"], json!("webp"));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));
        rt.state.tell(1.0);
        let toast = rt.state.toasts.last().unwrap();
        assert_eq!(toast.text, "Back to WebP");
    }
}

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

/// Closing the prompt for the password calls a change off. That is no failure to tell of: a switch goes
/// back, a dialog keeps what was typed, and taking a change back is still to be done.
#[test]
fn what_is_called_off_did_not_fail() {
    let called_off = |rt: &mut Runtime<AppState>, id: u32| {
        rt.state.metrics.dismissed(1_000_000 + id);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let undo = |rt: &mut Runtime<AppState>| {
        rt.state.metrics.unsent.clear();
        let mods = Mods { ctrl: true, cmd: true, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
        rt.state.metrics.unsent.len()
    };
    // A switch.
    let mut rt = app(machine(Hub::Security), (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    let was = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap();
    let before = texts(&rt);
    rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.metrics.flag(Metric::SecurityFirewall), Some(!was));
    called_off(&mut rt, 1);
    assert_eq!(rt.state.metrics.flag(Metric::SecurityFirewall), Some(was));
    assert_eq!(texts(&rt), before);
    assert_eq!(undo(&mut rt), 0, "there is nothing to take back");

    // Taking one back, from another page.
    rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.open(Hub::Sound);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(undo(&mut rt), 1);
    called_off(&mut rt, 3);
    assert!(rt.state.toasts.is_empty(), "{:?}", rt.state.toasts);
    assert_eq!(undo(&mut rt), 1, "it can't be tried again");

    // A dialog.
    let mut rt = app(machine(Hub::Accounts), (1040.0, 1200.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "accounts.full_name button");
    write(&mut rt, "desk");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    asked(&mut rt);
    called_off(&mut rt, 1);
    assert_eq!(rt.state.typed("dialog-value"), "desk");
    assert!(rt.state.overlay.is_some(), "what was typed is lost");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!("desk"), "it can't be sent again");
}

/// The focus goes from control to control, past the hints and errors written beside them.
#[test]
fn a_control_says_its_hint_and_how_its_change_went() {
    let node = |rt: &Runtime<AppState>, key: &str| {
        spoken(rt).into_iter().map(|(node, _)| node).find(|n| n["key"] == key).unwrap_or_else(|| panic!("no {key}"))
    };
    let about = |rt: &Runtime<AppState>, key: &str| node(rt, key)["description"].as_str().unwrap_or("").to_string();

    let rt = app(machine(Hub::Network), (1040.0, 6000.0));
    assert_eq!(about(&rt, "network.speed_test button"), "Measures your download and upload speed.");
    assert_eq!(about(&rt, "network.dns-trigger"), "Looks up website addresses. Asks for your password.");
    assert_eq!(about(&rt, "list network.wifi_networks Cafe button 0"), "Weak · Open to anyone");
    assert_eq!(about(&rt, "open-security"), Hub::Security.description());
    let rt = app(machine(Hub::Appearance), (1040.0, 6000.0));
    assert_eq!(about(&rt, "appearance.text_size-slider"), "Used in the bar, menus, terminals, and many apps.");
    assert_eq!(about(&rt, "swatches"), "Used by GTK apps, but not by Atmos.");

    // A switch is its whole row, whose words would be read a second time.
    let mut rt = app(machine(Hub::Workspaces), (1040.0, 6000.0));
    let hint = "Swipe with three fingers on the touchpad to switch workspaces.";
    assert_eq!(about(&rt, "workspaces.swipe"), hint);
    let inside = node(&rt, "workspaces.swipe")["children"].to_string().replace('\u{a0}', " ");
    assert!(!inside.contains(hint) && !inside.contains("Swipe on"), "{inside}");

    // It is announced as it fails. The switch, which has the focus, would be read out as well if
    // its description changed with that.
    rt.poll = Some(atmos::live::poll);
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "workspaces.swipe");
    rt.state.metrics.answer(1_000_001, Err("Hyprland refused it".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), ["Hyprland refused it."]);
    assert_eq!(about(&rt, "workspaces.swipe"), hint);
    // Whoever comes back to it is told.
    key(&mut rt, Key::Tab);
    assert_eq!(about(&rt, "workspaces.swipe"), hint, "it changes in the moment the focus leaves");
    (0..30).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert_eq!(about(&rt, "workspaces.swipe"), "Hyprland refused it.");

    // What a dialog asks about is read as it opens.
    let mut rt = app(machine(Hub::Network), (1040.0, 6000.0));
    press(&mut rt, "list network.wifi_networks Home: attic › Forget");
    let body =
        rt.elements().into_iter().find(|e| e.path.ends_with("/body/held/about/text")).and_then(|e| e.text).unwrap();
    assert_eq!(about(&rt, "dialog"), body.replace('\u{a0}', " "));
}

/// Why a change failed goes below the row where there is no room beside the control, which stays
/// where it is and keeps the focus.
#[test]
fn a_failed_change_has_room_to_say_why() {
    let why = "hyprctl: the setting could not be written to ~/.config/hypr/atmos.lua: permission denied";
    let mut seen = 0;
    for hub in [Hub::Input, Hub::Displays, Hub::Power, Hub::Sound, Hub::Windows, Hub::System, Hub::Bar, Hub::Idle] {
        let before = app(machine(hub), (480.0, 4000.0)).elements();
        for metric in Metric::ALL.iter().filter(|m| m.writable()) {
            let end = format!("/{}", metric.name());
            let Some(row) = before.iter().find(|e| e.path.ends_with(&end)) else { continue };
            seen += 1;
            let mut s = machine(hub);
            s.metrics.fail(metric.name(), why.into());
            let after = app(s, (480.0, 4000.0)).elements();
            let Some(line) = after.iter().find(|e| e.path == format!("{}/{} outcome", row.path, metric.name())) else {
                panic!("{end} doesn't say why below the row");
            };
            assert!(line.rect[2] > 300.0 && line.rect[3] < 40.0, "{end}: {:?}", line.rect);
            // Everything else in the row is there still, beside each other as before.
            for part in before.iter().filter(|e| e.path.starts_with(&format!("{}/", row.path))) {
                let now = after.iter().find(|e| e.path == part.path).unwrap_or_else(|| panic!("{} is gone", part.path));
                let same = (now.rect[0] - part.rect[0]).abs() < 1.0 && (now.rect[2] - part.rect[2]).abs() < 1.0;
                assert!(same, "{}: {:?}, then {:?}", part.path, part.rect, now.rect);
                assert!(now.rect[1] + now.rect[3] <= line.rect[1] + 0.5, "{} is in the way", part.path);
            }
        }
    }
    assert!(seen > 30, "only {seen} settings");

    // The slider that was just moved can be moved again right away.
    let mut rt = app(machine(Hub::Input), (480.0, 4000.0));
    let focused = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path);
    for _ in 0..80 {
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        if focused(&rt).is_some_and(|path| path.contains("/input.sensitivity/")) {
            break;
        }
    }
    let on = focused(&rt).filter(|path| path.contains("/input.sensitivity/")).expect("the slider has the focus");
    rt.state.metrics.fail("input.sensitivity", why.into());
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.elements().iter().any(|e| e.path.ends_with("/input.sensitivity outcome")));
    assert_eq!(focused(&rt), Some(on));
}

/// A change leads to its setting, and what was done to the page it was done on.
#[test]
fn a_change_leads_to_its_setting() {
    let open = || {
        let mut s = machine(Hub::Changes);
        let row = |id: &str, name: &str, was: Option<&str>, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1.0});
        let rows = [
            row("1", "idle.lock", Some("300"), "600"),
            row("2", "services.stop", None, "sshd.service"),
            row("3", "gone.setting", Some("1"), "2"),
        ];
        let rows = rows.into_iter().map(|row| serde_json::from_value(row).unwrap()).collect();
        s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
        app(s, (1040.0, 900.0))
    };
    let mut rt = open();
    press(&mut rt, "list atmos.changes 1 show");
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Idle, Some("idle.lock")));
    let mut rt = open();
    press(&mut rt, "list atmos.changes 2 show");
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Services, None));
    // Of a later Atmos.
    assert!(open().find("list atmos.changes 3 show").is_none());
}

/// How long ago a change was made is quick to read. When it was is told to whoever points at it.
#[test]
fn a_change_tells_its_exact_time() {
    let mut s = machine(Hub::Changes);
    let row = json!({"id": "1", "at": 1e12, "when": "Sun 9 Sep 2001, 03:46", "name": "windows.blur", "was": "true", "now": "false"});
    let table = json!({"state": "ok", "at": 1, "rows": [row]});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let exact = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Sun 9 Sep 2001, 03:46");
    assert!(!exact(&rt));
    let [x, y, w, h] = rect_of(&rt, "/list atmos.changes 1 value");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(exact(&rt), "{:?}", rt.state.tip);

    // It is found by its date and its time.
    let mut s = machine(Hub::Changes);
    let row = |i: u32| json!({"id": format!("{i}"), "at": 1e12, "when": format!("Sun {i} Sep 2001, 03:4{}", i % 10), "name": "windows.blur", "was": "true", "now": "false"});
    let rows: Vec<_> = (1..13).map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, "list atmos.changes");
    for (query, count) in [("sun 12 sep", "1 of 12"), ("03:41", "2 of 12")] {
        rt.state.empty_field("list atmos.changes");
        rt.invalidate();
        write(&mut rt, query);
        assert!(texts(&rt).iter().any(|t| t == count), "{query}: {:?}", texts(&rt));
    }
}

/// All that Atmos has changed is taken back from a window that asks, not by the press itself.
#[test]
fn everything_can_be_taken_back() {
    let mut rt = app(machine(Hub::Changes), (1040.0, 900.0));
    press(&mut rt, "atmos.reset button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "atmos.reset", "value": {}}));
    rt.state.metrics.answer(1_000_001, Ok("Continue in the terminal window that opens.".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t == "Continue in the terminal window that opens."));
}

/// Ctrl+Z makes the last setting as it was, then the one before, and says so.
#[test]
fn the_last_change_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>, shift: bool| {
        let mods = Mods { ctrl: true, cmd: true, shift, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
    };
    let sent = |rt: &mut Runtime<AppState>| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        let of = |body: &Json| (body["key"].as_str().unwrap_or_default().to_string(), body["value"].clone());
        all.iter().map(of).collect::<Vec<_>>()
    };
    let mut answered = 0;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        answered += 1;
        rt.state.metrics.answer(1_000_000 + answered, how);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    undo(&mut rt, false);
    assert!(sent(&mut rt).is_empty(), "nothing was changed yet");

    // A slider that is moved is one change, however many steps it takes.
    for to in [50.0, 60.0, 70.0] {
        rt.state.metrics.set(Metric::AudioMicrophoneVolume, Value::Number(to));
        answer(&mut rt, Ok(String::new()));
    }
    let muted = rt.state.metrics.flag(Metric::AudioMicrophoneMuted).unwrap();
    rt.state.metrics.set(Metric::AudioMicrophoneMuted, Value::Flag(!muted));
    answer(&mut rt, Ok(String::new()));
    // What failed changed nothing.
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(10.0));
    answer(&mut rt, Err("no".into()));
    rt.state.open(Hub::Power);
    rt.invalidate();
    settle(&mut rt);
    sent(&mut rt);

    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "nothing was taken back yet");
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_muted".into(), json!(muted))]);
    assert!(!texts(&rt).iter().any(|t| t.starts_with("Back to")), "it isn't done yet");
    answer(&mut rt, Ok(String::new()));
    let said = if muted { "Back to On" } else { "Back to Off" };
    assert!(texts(&rt).iter().any(|t| t == said), "{:?}", texts(&rt));
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(40.0))]);
    answer(&mut rt, Err("the microphone is gone".into()));
    assert!(texts(&rt).iter().any(|t| t == "The microphone is gone."), "{:?}", texts(&rt));
    // That can be tried again.
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(40.0))]);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt, false);
    assert!(sent(&mut rt).is_empty(), "there is nothing before that");

    // With Shift it goes the other way, to where the slider was left.
    undo(&mut rt, true);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(70.0))]);
    answer(&mut rt, Ok(String::new()));
    assert!(texts(&rt).iter().any(|t| t == "Changed to 70% again"), "{:?}", texts(&rt));
    undo(&mut rt, true);
    assert_eq!(sent(&mut rt), [("audio.microphone_muted".into(), json!(!muted))]);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "there is nothing after that");
    // Not after something else was changed.
    undo(&mut rt, false);
    answer(&mut rt, Ok(String::new()));
    rt.state.metrics.put(Metric::AudioVolume, single(State::Ok, Value::Number(30.0)));
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(10.0));
    answer(&mut rt, Ok(String::new()));
    sent(&mut rt);
    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "it goes another way now");
}

/// The volume has keys and Omarchy has a menu for themes. What was set with those is there again after going back
/// and forth, and not what Atmos had made of it before.
#[test]
fn going_forth_leads_to_where_it_was() {
    let step = |rt: &mut Runtime<AppState>, forth: bool| {
        rt.state.metrics.unsent.clear();
        assert!(rt.state.go_over(forth));
        let id = rt.state.metrics.next_job() - 1;
        let asked = std::mem::take(&mut rt.state.metrics.unsent).remove(0)["value"].clone();
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        asked
    };
    let volume = |to: f64| single(State::Ok, Value::Number(to));
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.state.metrics.put(Metric::AudioVolume, volume(30.0));
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(50.0));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    // Read a little off from where it was set, it is still that.
    rt.state.metrics.put(Metric::AudioVolume, volume(50.2));
    assert_eq!((step(&mut rt, false), step(&mut rt, true)), (json!(30.0), json!(50.0)));
    rt.state.metrics.put(Metric::AudioVolume, volume(80.0));
    assert_eq!((step(&mut rt, false), step(&mut rt, true)), (json!(30.0), json!(80.0)));
    // The same the other way.
    assert_eq!(step(&mut rt, false), json!(30.0));
    rt.state.metrics.put(Metric::AudioVolume, volume(10.0));
    assert_eq!((step(&mut rt, true), step(&mut rt, false)), (json!(80.0), json!(10.0)));

    // Also from a page that has nothing to do with it, which goes on reading what may be gone back to.
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.state.metrics.put(Metric::AudioVolume, volume(30.0));
    let follows = |rt: &Runtime<AppState>| rt.state.followed_metrics().contains(&Metric::AudioVolume);
    rt.state.open(Hub::Tweaks);
    assert!(!follows(&rt));
    rt.state.open(Hub::Sound);
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(50.0));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.open(Hub::Tweaks);
    assert!(follows(&rt));
    rt.state.metrics.put(Metric::AudioVolume, volume(80.0));
    assert_eq!(step(&mut rt, false), json!(30.0));
    assert!(follows(&rt), "it can be made again");
    assert_eq!(step(&mut rt, true), json!(80.0));

    // So has a display.
    let light = |to: f64| {
        let table = json!({"state": "ok", "at": 1, "rows": [{"name": "eDP-1", "brightness": to}]});
        serde_json::from_value::<Reading>(table).unwrap()
    };
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    rt.state.metrics.put(Metric::DisplaysLight, light(62.0));
    rt.state.set_level(&Lever::of(Metric::DisplaysBrightness, "eDP-1"), 70.0);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.metrics.put(Metric::DisplaysLight, light(40.0));
    let (back, forth) = (step(&mut rt, false), step(&mut rt, true));
    assert_eq!((&back["brightness"], &forth["brightness"]), (&json!(62.0), &json!(40.0)));
}

/// One display's brightness goes back as well. What no key takes back isn't passed over for an
/// older change, and somebody who types takes back what was typed.
#[test]
fn only_the_last_change_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>| {
        rt.state.metrics.unsent.clear();
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
        std::mem::take(&mut rt.state.metrics.unsent)
    };
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let light = json!({"state": "ok", "at": 1, "rows": [{"name": "eDP-1", "brightness": 62.0}]});
    rt.state.metrics.put(Metric::DisplaysLight, serde_json::from_value(light).unwrap());
    let lever = Lever::of(Metric::DisplaysBrightness, "eDP-1");
    for to in [70.0, 80.0] {
        rt.state.set_level(&lever, to);
    }
    // Also from a page that knows neither the display nor its name.
    rt.state.open(Hub::Power);
    rt.state.metrics.watch(&[]);
    let body = undo(&mut rt);
    let said: Vec<_> = rt.state.taken.values().map(|(_, said)| said.as_str()).collect();
    assert_eq!(said, ["Brightness of Built-in display is back to 62%"]);
    assert_eq!(body.len(), 1);
    assert_eq!((&body[0]["key"], &body[0]["value"]["brightness"]), (&json!("displays.set_brightness"), &json!(62.0)));
    assert!(undo(&mut rt).is_empty());

    let set = |rt: &mut Runtime<AppState>| rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(false));
    rt.state.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(true)));
    set(&mut rt);
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    assert!(undo(&mut rt).is_empty(), "while something is typed");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    let stop = atmos::metrics::Call::new(atmos::metrics::Action::ServicesStop).with("name", "sshd.service");
    rt.state.run(&stop);
    assert!(undo(&mut rt).is_empty(), "a service was stopped after it");
    rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(true));
    set(&mut rt);
    assert_eq!(undo(&mut rt).len(), 1, "one that comes after is taken back again");
}

/// Without its login screen the machine starts with a text login, where there is no Atmos to turn it on again.
#[test]
fn turning_off_the_login_screen_asks_first() {
    let table = |on: bool| -> Reading {
        let row = json!({"name": "greetd.service", "about": "", "state": "running", "running": true,
            "failed": false, "at_start": on, "can_enable": true});
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap()
    };
    const SWITCH: &str = "list services.system greetd.service switch";
    let asks = |rt: &Runtime<AppState>| texts(rt).contains(&"Turn off “Starts at boot” for greetd?".into());
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesSystem, table(true));
    let mut rt = app(s, (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, SWITCH);
    assert!(asks(&rt), "{:?}", texts(&rt));
    assert!(rt.state.metrics.unsent.is_empty());
    press(&mut rt, "dialog-cancel");
    assert!(!asks(&rt) && rt.state.metrics.unsent.is_empty());

    press(&mut rt, SWITCH);
    press(&mut rt, "dialog-accept");
    let sent = asked(&mut rt);
    assert_eq!((&sent["key"], &sent["value"]["name"]), (&json!("services.disable"), &json!("greetd.service")));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.metrics.put(Metric::ServicesSystem, table(false));
    rt.invalidate();
    settle(&mut rt);
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "services.enable", "it can be taken back");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    settle(&mut rt);

    // It is on now, although its row hasn't been read again. That asks just the same.
    press(&mut rt, SWITCH);
    assert!(asks(&rt) && rt.state.metrics.unsent.is_empty());
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt)["key"], "services.disable");
    rt.state.metrics.answer(1_000_003, Ok(String::new()));
    settle(&mut rt);

    // Turning it on is no trouble.
    press(&mut rt, SWITCH);
    assert!(!asks(&rt));
    assert_eq!(asked(&mut rt)["key"], "services.enable");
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
        let mut rt = app(machine(hub), (1040.0, 1600.0));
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

/// The switch of a row moves as it is flipped, not only once that is done, and can be flipped back meanwhile. It
/// goes back if it couldn't be done, and otherwise stays until the row is read again.
#[test]
fn a_switch_of_a_row_moves_at_once() {
    let lists = [
        (Hub::Applications, "apps.installed"),
        (Hub::Applications, "apps.startup"),
        (Hub::Agentic, "agents.installed"),
        (Hub::Network, "network.vpns"),
        (Hub::Hooks, "hooks.scripts"),
        (Hub::Services, "services.user"),
        (Hub::Services, "services.system"),
        (Hub::Workspaces, "workspaces.rules"),
    ];
    let mut waits = Vec::new();
    for (hub, list) in lists {
        let mut rt = app(machine(hub), (1040.0, 6000.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let own = format!("/list {list} ");
        let all = rt.elements();
        let switch = all.iter().find(|e| e.role == "switch" && e.path.contains(&own) && e.focusable);
        let switch = switch.unwrap_or_else(|| panic!("no switch in {list}")).clone();
        let on = |rt: &Runtime<AppState>| {
            let all = crate::spoken(rt);
            let (node, _) = all.iter().find(|(node, _)| node["name"] == switch.label.as_deref().unwrap()).unwrap();
            node["states"].to_string().contains("\"checked")
        };
        let flip = |rt: &mut Runtime<AppState>| {
            let [x, y, w, h] = switch.rect;
            rt.pointer_move(x + w - 20.0, y + h / 2.0);
            rt.pointer_down(x + w - 20.0, y + h / 2.0);
            rt.pointer_up(x + w - 20.0, y + h / 2.0);
            settle(rt);
            asked(rt)
        };
        let answer = |rt: &mut Runtime<AppState>, id: u32, answer: Result<String, String>| {
            rt.state.metrics.answer(id, answer);
            rt.invalidate();
            settle(rt);
        };
        let was = on(&rt);
        let there = flip(&mut rt);
        assert_eq!(on(&rt), !was, "{list} waits");
        let back = flip(&mut rt);
        assert_eq!(on(&rt), was, "{list} can't be flipped back");
        assert_ne!(there, back, "{list}");
        assert_eq!(flip(&mut rt), there, "{list}");
        // What was asked for before is done, and the row may have been read in between.
        answer(&mut rt, 1_000_001, Ok(String::new()));
        answer(&mut rt, 1_000_002, Ok(String::new()));
        assert_eq!(on(&rt), !was, "{list}");
        answer(&mut rt, 1_000_003, Err("it broke".into()));
        assert_eq!(on(&rt), was, "{list} doesn't tell that it failed");

        assert_eq!(flip(&mut rt), there, "{list}");
        answer(&mut rt, 1_000_004, Ok(String::new()));
        assert_eq!(on(&rt), !was, "{list} goes back before its row is read again");
        waits.push((list, rt, was, switch.label.clone().unwrap()));
    }
    // What is read counts in the end, whatever was said.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    for (list, mut rt, was, name) in waits {
        settle(&mut rt);
        let all = crate::spoken(&rt);
        let (node, _) = all.iter().find(|(node, _)| node["name"] == *name).unwrap();
        assert_eq!(node["states"].to_string().contains("\"checked"), was, "{list}");
    }
}

/// So does a picker of a row show at once what was chosen, and can be used again meanwhile.
#[test]
fn a_picker_of_a_row_shows_its_choice_at_once() {
    let scale = "list displays.connected eDP-1 Scale";
    let pickers = [
        (Hub::Displays, "list displays.connected eDP-1 Resolution"),
        (Hub::Displays, "list displays.connected eDP-1 Refresh rate"),
        (Hub::Displays, scale),
        (Hub::Displays, "list displays.connected eDP-1 Rotation"),
        (Hub::Workspaces, "list workspaces.rules 4 Display"),
    ];
    let mut waits = Vec::new();
    for (hub, picker) in pickers {
        let mut s = machine(hub);
        let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
        let mut second = both.rows[0].clone();
        second["name"] = json!("DP-9");
        second["title"] = json!("Other");
        both.rows.push(second);
        s.metrics.put(Metric::DisplaysConnected, both);
        let mut rt = app(s, (1040.0, 3000.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let trigger = format!("{picker}-trigger");
        let shown = |rt: &Runtime<AppState>| {
            let own = format!("/{trigger}/");
            rt.elements().into_iter().find(|e| e.path.contains(&own) && e.text.is_some()).and_then(|e| e.text).unwrap()
        };
        // Chooses the first option that says something else, and tells what that is.
        let other = |rt: &mut Runtime<AppState>| {
            let was = shown(rt);
            press(rt, &trigger);
            let options =
                rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("option-")));
            let names = options.filter(|e| e.role == "option").map(|e| (e.key.unwrap(), e.label.unwrap_or_default()));
            let (key, name) = names.into_iter().find(|(_, name)| *name != was).unwrap();
            press(rt, &key);
            (was, name, asked(rt))
        };
        let answer = |rt: &mut Runtime<AppState>, id: u32, answer: Result<String, String>| {
            rt.state.metrics.answer(id, answer);
            rt.invalidate();
            settle(rt);
        };
        let (was, chosen, _) = other(&mut rt);
        assert_eq!(shown(&rt), chosen, "{picker} waits");
        answer(&mut rt, 1_000_001, Err("it broke".into()));
        assert_eq!(shown(&rt), was, "{picker} doesn't tell that it failed");

        let (_, chosen, _) = other(&mut rt);
        let (before, again, _) = other(&mut rt);
        assert_eq!((&before, shown(&rt)), (&chosen, again.clone()), "{picker} can't be used again");
        answer(&mut rt, 1_000_002, Ok(String::new()));
        answer(&mut rt, 1_000_003, Ok(String::new()));
        assert_eq!(shown(&rt), again, "{picker} goes back before its row is read again");
        if picker == scale {
            // What isn't kept is gone at once.
            let (_, chosen, _) = other(&mut rt);
            answer(&mut rt, 1_000_004, Ok(String::new()));
            assert_eq!(shown(&rt), chosen);
            rt.state.metrics.settle_trial("displays.set_scale eDP-1", false);
            rt.invalidate();
            settle(&mut rt);
            assert_eq!(shown(&rt), was);
        }
        waits.push((picker, rt, trigger, was));
    }
    std::thread::sleep(std::time::Duration::from_millis(2100));
    for (picker, mut rt, trigger, was) in waits {
        settle(&mut rt);
        let own = format!("/{trigger}/");
        let shown = rt.elements().into_iter().find(|e| e.path.contains(&own) && e.text.is_some()).and_then(|e| e.text);
        assert_eq!(shown.unwrap(), was, "{picker}");
    }
}

/// Whoever is asked to keep a new arrangement is told which it is, and not where each display is in points.
#[test]
fn a_new_arrangement_is_told_in_words() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Displays);
        on_trial(&mut s);
        let mut trial = s.metrics.get(Metric::AtmosTrials).clone();
        trial.rows[0]["name"] = json!("displays.arrange");
        trial.rows[0]["change"] = json!("Displays: DP-2=1440x0 eDP-1=0x0 → DP-2=0x0 eDP-1=9000x0");
        s.metrics.put(Metric::AtmosTrials, trial);
        let rt = app(s, (width, 1200.0));
        let all = texts(&rt);
        assert!(all.iter().any(|t| t == "Keep the new arrangement?"), "{all:?}");
        let change = all.iter().find(|t| t.contains(" → ")).expect("it says what changes");
        assert!(change.contains(" left of ") && !change.contains("1440x0"), "{change}");
    }
}

/// When a change was made is told in one column, whether or not it can be undone or shown.
#[test]
fn the_times_of_changes_line_up() {
    // Far enough apart that none is part of another.
    let row = |id: u32, name: &str, was: &str, now: &str| json!({"id": id.to_string(), "at": f64::from(id) * 600_000.0, "when": "1 Jan 1970, 00:00", "name": name, "was": was, "now": now});
    let rows = vec![
        row(4, "windows.shadow", "true", "false"),
        row(3, "network.wifi", "false", "true"),
        row(2, "network.wifi", "true", "false"),
        row(1, "gone.since", "1", "2"),
    ];
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Changes);
        s.metrics.put(Metric::AtmosChanges, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let rt = app(s, (width, 900.0));
        let all = texts(&rt);
        let count = |what: &str| all.iter().filter(|t| *t == what).count();
        assert_eq!((count("Undo"), count("Show")), (2 + 1, 3), "the title of a section is the third");
        let ends: Vec<_> = rt
            .elements()
            .iter()
            .filter(|e| e.path.contains("atmos.changes") && e.path.ends_with("/value-box"))
            .map(|e| e.rect[0] + e.rect[2])
            .collect();
        assert_eq!(ends.len(), 4);
        assert!(ends.iter().all(|x| (x - ends[0]).abs() < 1.0), "{ends:?} at {width}");
    }
}

/// What it was and what it is now are both told, however long they are. The whole is in the tooltip.
#[test]
fn a_long_change_tells_both_ends() {
    let long =
        |name: &str| format!("/home/user/{name}-wallpaper-with-a-very-long-name-from-a-camera-20260412-183412.jpg");
    let row = |was: &str, now: &str| json!({"id": "1", "at": 1000.0, "when": "1 Jan 1970, 00:00", "name": "appearance.wallpaper", "was": was, "now": now});
    for (was, now, starts) in [
        (long("first"), long("second"), ("First Wall", "Second Wa")),
        ("/a/first.jpg".into(), long("second"), ("First →", "Second Wallpaper")),
        (long("first"), "/a/second.jpg".into(), ("First Wallpaper", "Second")),
    ] {
        for width in [560.0, 1040.0] {
            let mut s = machine(Hub::Changes);
            s.metrics.put(Metric::AtmosChanges, Reading { rows: vec![row(&was, &now)], ..reading(State::Ok, []) });
            // Without its menu there is nothing to say of whether the old one is still there.
            s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(now.clone())));
            let mut rt = app(s, (width, 900.0));
            let line = rt.elements().into_iter().find(|e| e.path.ends_with("atmos.changes 1 hint")).expect("no line");
            let words = line.text.clone().unwrap();
            let (_, after) = words.split_once(" → ").expect("no arrow");
            assert!(words.starts_with(starts.0) && after.starts_with(starts.1), "{width}: {words}");
            let needs = rune::text::advance(&words, atmos::theme::type_::HINT);
            assert!(needs <= line.rect[2] + 0.5, "{width}: “{words}” needs {needs} of {}", line.rect[2]);
            if words.contains('…') {
                rt.pointer_move(line.rect[0] + 5.0, line.rect[1] + 5.0);
                settle(&mut rt);
                let whole = |t: &str| !t.contains('…') && t.contains(" → ");
                assert!(rt.elements().iter().any(|e| e.path.contains("/tip/") && e.text.as_deref().is_some_and(whole)));
            } else {
                assert!(width > 1000.0, "{words}");
            }
        }
    }
}

/// The apps of the dock are one setting for profiles. The log has their names, and not what their files are called.
#[test]
fn the_apps_of_the_dock_are_logged_by_name() {
    let mut s = machine(Hub::Changes);
    let app = json!({"id": "google-chrome", "name": "Google Chrome", "comment": "", "source": "", "icon": "", "at_login": false});
    s.metrics
        .put(Metric::AppsInstalled, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [app]})).unwrap());
    s.metrics.put(Metric::DockApps, single(State::Ok, Value::Text(String::new())));
    let row = json!({"id": "1", "name": "dock.apps", "at": 1_700_000_000, "was": "google-chrome, gone", "now": ""});
    s.metrics
        .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
    let rt = super::app(s, (1040.0, 800.0));
    let texts: Vec<_> = texts(&rt).iter().map(|text| plain(text)).collect();
    for said in ["Bar: Apps in the dock", "Google Chrome, gone → No apps"] {
        assert!(texts.iter().any(|text| text == said), "{said}: {texts:?}");
    }
}

/// The log has a heading for each stretch of time that has changes, by the ages in its rows. A search has none, and
/// neither has a log of a single day.
#[test]
fn the_log_has_headings_by_age() {
    const HOUR: f64 = 3_600_000.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() * 1000.0;
    let shown = |hours: &[f64], query: &str| {
        let mut s = machine(Hub::Changes);
        let row = |(i, hours): (usize, &f64)| json!({"id": i.to_string(), "at": now - hours * HOUR, "name": "audio.test", "now": format!("Number {i}")});
        let rows = hours.iter().enumerate().map(row).collect();
        s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
        *s.field("list atmos.changes") = rune::TextEdit::new(query);
        let rt = app(s, (1040.0, 2000.0));
        let of_list = |e: &rune::ElementInfo| e.path.contains("list atmos.changes") && e.text.is_some();
        let all = rt.elements().into_iter().filter(of_list).filter_map(|e| e.text);
        all.filter(|t| t.ends_with(" ago") || ["Last ", "Older "].iter().any(|b| t.starts_with(b))).collect::<Vec<_>>()
    };
    let ages = [1.5, 23.5, 24.5, 160.0, 170.0, 700.0, 740.0, 741.0, 742.0, 743.0, 744.0, 745.0];
    let all = shown(&ages, "");
    let heads = |all: &[String]| all.iter().filter(|text| !text.ends_with(" ago")).cloned().collect::<Vec<_>>();
    assert_eq!(heads(&all), ["Last 24 hours", "Last 7 days", "Last 30 days", "Older changes"]);
    assert!(all[1..4] == ["1 h ago", "23 h ago", "Last 7 days"], "{all:?}");
    assert!(heads(&shown(&ages, "number")).is_empty());
    assert!(heads(&shown(&ages[..2], "")).is_empty());
}

/// The log has the names that menus give to what was chosen, and knows what was changed outside Atmos, also when
/// their pages were never open. For that the page reads those settings, and no others.
#[test]
fn the_log_reads_what_it_is_about() {
    let mut s = machine(Hub::Changes);
    let row = |id: &str, name: &str, was: &str, now: &str| json!({"id": id, "at": 1000, "name": name, "was": was, "now": now});
    let rows = [
        row("1", "defaults.editor", "nvim", "cursor"),
        row("2", "bar.position", "top", "left"),
        row("3", "windows.shadow", "true", "false"),
    ];
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    s.metrics.put(Metric::DefaultsEditor, reading(State::Pending, []));
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let follows = |rt: &Runtime<AppState>, metric| rt.state.followed_metrics().contains(&metric);
    for metric in [Metric::DefaultsEditor, Metric::BarPosition, Metric::WindowsShadow] {
        assert!(follows(&rt, metric), "{metric:?}");
    }
    assert!(!follows(&rt, Metric::DefaultsBrowser), "the log says nothing of it");
    let editors = json!([{"value": "nvim", "label": "Neovim"}, {"value": "cursor", "label": "Cursor"}]);
    let said = json!({"state": "ok", "at": 1, "values": {"": "cursor"}, "options": editors});
    rt.state.metrics.put(Metric::DefaultsEditor, serde_json::from_value(said).unwrap());
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|text| plain(text) == "Neovim → Cursor"), "{:?}", texts(&rt));
    rt.state.open(Hub::Home);
    assert!(!follows(&rt, Metric::DefaultsEditor), "only where the log is");
}

/// A circle turns beside "Working…", so that something slow doesn't look stuck. It goes with the words, and
/// moves nothing in its row.
#[test]
fn a_circle_turns_while_something_is_done() {
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    let before = rect_of(&rt, "/windows.blur");
    let circle = |rt: &Runtime<AppState>| {
        rt.elements().iter().find(|e| e.path.ends_with("/busy/circle")).map(|e| (e.path.clone(), e.rect))
    };
    assert!(circle(&rt).is_none());
    press(&mut rt, "windows.blur");
    let (path, [_, y, w, h]) = circle(&rt).expect("a circle");
    assert!(path.contains("windows.blur") && w == h, "{path} {w} {h}");
    let [_, top, _, high] = rect_of(&rt, "/busy/says");
    assert!(((y + h / 2.0) - (top + high / 2.0)).abs() < 1.0, "it stands beside the middle of the words");
    assert_eq!(rect_of(&rt, "/windows.blur"), before);
    // Only the words are read out.
    assert!(!rt.accessibility_json().to_string().contains("circle"));

    rt.state.metrics.answer(1_000_001, Ok(Default::default()));
    rt.invalidate();
    settle(&mut rt);
    assert!(circle(&rt).is_none());
}

/// A VPN that asks for something in a terminal window isn't connected yet: its switch says so, and there is nothing
/// to take back.
#[test]
fn a_vpn_that_goes_on_in_a_terminal_is_not_connected_yet() {
    for (said, on) in [("Continue in the terminal window that opens.", false), ("", true)] {
        let mut rt = app(machine(Hub::Network), (560.0, 1600.0));
        let vpn = json!({"id": "0a", "name": "Work", "kind": "VPN", "on": false});
        rt.state.metrics.put(Metric::NetworkVpns, Reading { rows: vec![vpn], ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        let high = rect_of(&rt, "/list network.vpns 0a")[3];
        press(&mut rt, "list network.vpns 0a switch");
        assert!(rt.find("take-back").is_some());
        rt.state.metrics.answer(1_000_001, Ok(said.into()));
        rt.invalidate();
        settle(&mut rt);
        let of =
            |node: &Json| node["role"] == "switch" && node["name"].as_str().is_some_and(|name| name.contains("Work"));
        let all = spoken(&rt);
        let (switch, _) = all.iter().find(|(node, _)| of(node)).expect("its switch");
        assert_eq!(switch["states"].to_string().contains("\"checked"), on, "{switch}");
        assert_eq!(rt.state.metrics.last_made().is_some(), on);
        assert!(said.is_empty() || texts(&rt).iter().any(|t| plain(t) == said));
        assert_eq!(rect_of(&rt, "/list network.vpns 0a")[3], high);
    }
}

/// A VPN that can't be connected yet says why beside its switch, before anybody tries.
#[test]
fn a_vpn_says_what_it_needs() {
    let mut rt = app(machine(Hub::Network), (560.0, 1600.0));
    let vpn = |id: &str, name: &str, kind: &str, needs: Json| json!({"id": id, "name": name, "kind": kind, "on": false, "needs": needs});
    let rows =
        vec![vpn("tailscale", "Tailscale", "Tailscale", json!("Not signed in")), vpn("0a", "Work", "VPN", Json::Null)];
    rt.state.metrics.put(Metric::NetworkVpns, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    let details = |of: &str| {
        let row = format!("/list network.vpns {of}/");
        let all = rt.elements().into_iter().filter(|e| e.path.contains(&row));
        all.filter_map(|e| Some(plain(&e.text?))).collect::<Vec<_>>()
    };
    assert_eq!([details("tailscale"), details("0a")], [["Tailscale", "Not signed in"], ["Work", "VPN"]]);
}

/// How long ago something was goes on while its page is open, though nothing else is read.
#[test]
fn times_ago_go_on() {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    // An hour ago in three seconds.
    let at = (now() - 3597.0) * 1000.0;
    let change = json!({"id": "1", "at": at, "name": "windows.blur", "was": "true", "now": "false"});
    let crash = json!({"name": "paint", "path": "", "times": 1.0, "notify": true, "last": at});
    let pages = [
        (Hub::Changes, Metric::AtmosChanges, change, ""),
        (Hub::Diagnostics, Metric::DiagnosticsCrashes, crash, "Last crash "),
    ];
    let windows: Vec<_> = pages
        .into_iter()
        .map(|(hub, metric, row, before)| {
            let mut s = machine(hub);
            s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
            let mut rt = app(s, (1040.0, 3000.0));
            rt.poll = Some(atmos::live::poll);
            settle(&mut rt);
            (rt, metric, before)
        })
        .collect();
    std::thread::sleep(std::time::Duration::from_secs_f64((at / 1000.0 + 3601.0 - now()).max(0.0)));
    for (mut rt, metric, before) in windows {
        for _ in 0..70 {
            rt.frame(1.0);
        }
        let want = format!("{before}1 h ago");
        assert!(texts(&rt).iter().any(|text| plain(text) == want), "{metric:?}: {:?}", texts(&rt));
    }
}

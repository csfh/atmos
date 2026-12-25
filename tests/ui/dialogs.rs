//! Dialogs, their fields, and choosing files.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use super::{
    SMALL, announced, app, asked, key, long_reason, machine, plain, press, reading, rect_of, settle, single, spoken,
    text_size, texts, write,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::{Dialog, Overlay, Step, Target};
use atmos::{AppState, Hub};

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
    rt.state.metrics.answer(1_000_001, Err(reason.into()));
    rt.invalidate();
    settle(&mut rt);
    let shown = "A name can have up to 40 letters, digits, spaces, and dashes.";
    assert!(says(&rt, shown) && !says(&rt, "Working…"));
    assert_eq!(rt.state.typed("dialog-name"), "Evening!");
    key(&mut rt, Key::Backspace);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.save", "value": {"name": "Evening"}}));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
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
    assert_eq!(rt.state.toasts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["the disk is full"]);

    // One that is there already has a row, which tells it.
    rt.state.toasts.clear();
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
    assert!(rt.state.toasts.is_empty());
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
        assert_eq!(rt.state.fields.values().filter(|edit| edit.text == "x").count(), 1);
        assert!(escape(&mut rt), "{button}");
    }
    // A question.
    let mut rt = open(Hub::Profiles, "list profiles.saved Night › Remove");
    assert!(!outside(&mut rt) && escape(&mut rt));
    // A menu.
    let mut rt = open(Hub::Sound, "audio.output-trigger");
    assert!(outside(&mut rt));
}

/// Why a dialog was refused stays until something else is typed, and the field that was typed in
/// keeps the keyboard.
#[test]
fn a_refusal_goes_once_it_is_corrected() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2400.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "network.wifi_join button");
    write(&mut rt, "Hidden");
    key(&mut rt, Key::Tab);
    write(&mut rt, "wrong");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    // While it is under way, nothing can be typed that would be lost with the dialog.
    let read_only = |rt: &Runtime<AppState>| {
        let all = spoken(rt);
        let field = all.iter().find(|(node, _)| node["key"] == "dialog-password").unwrap();
        field.0["states"].to_string().contains("read-only")
    };
    assert!(read_only(&rt));
    write(&mut rt, "er");
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("Hidden", "wrong"));
    asked(&mut rt);
    rt.state.metrics.fail("network.wifi_join Hidden", "the password is incorrect".into());
    rt.invalidate();
    settle(&mut rt);
    let says = |rt: &Runtime<AppState>| texts(rt).contains(&"The password is incorrect.".into());
    let typed_in = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
    assert!(says(&rt));
    let (why, field) = (rect_of(&rt, "/problem"), rect_of(&rt, "/dialog-password-field"));
    assert!(why[1] > field[1] && why[1] < field[1] + field[3], "{why:?} is not at {field:?}");
    assert_eq!(typed_in(&rt).as_deref(), Some("dialog-password"));
    assert!(!read_only(&rt) && rt.state.sent.is_empty());
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(!says(&rt), "it still says what was wrong with something else");
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("Hidden", "wron"));
}

/// The buttons of a dialog are there however much it has to say, and why it was refused is in view.
#[test]
fn a_dialog_fits_a_small_window() {
    use atmos::state::{Dialog, Field, Step, Target};
    for window in SMALL {
        for fields in 1..=2 {
            let mut s = machine(Hub::System);
            text_size(&mut s, 20.0);
            s.ask(Dialog {
                title: "Add a variable to the environment of every program".into(),
                body: "What is running already doesn't see it until it is started again.".into(),
                fields: [Field::new("name", "Name"), Field::new("value", "Value")][..fields].to_vec(),
                button: "Add".into(),
                danger: false,
                target: Target::Set(Metric::SystemHostname),
                step: Step::Sent("system.hostname".into()),
            });
            s.metrics.fail("system.hostname", long_reason());
            let mut rt = app(s, window);
            rt.poll = Some(atmos::live::poll);
            rt.invalidate();
            settle(&mut rt);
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
    use atmos::state::{Dialog, Field, Step, Target};
    let mut s = machine(Hub::System);
    text_size(&mut s, 20.0);
    s.ask(Dialog {
        title: "Add a variable".into(),
        body: [long_reason(), long_reason()].join(" "),
        fields: vec![Field::new("name", "Name"), Field::new("value", "Value")],
        button: "Add".into(),
        danger: false,
        target: Target::Set(Metric::SystemHostname),
        step: Step::Asking,
    });
    let mut rt = app(s, (560.0, 420.0));
    settle(&mut rt);
    let typing = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).map(|e| e.path.clone());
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
    let Some(atmos::state::Overlay::Dialog(dialog)) = &mut rt.state.overlay else { panic!("the dialog closed") };
    dialog.body = "Short.".into();
    text_size(&mut rt.state, 13.0);
    rt.invalidate();
    settle(&mut rt);
    assert!(!seen(&rt), "a dialog that fits has a scroll bar");
}

/// A long value is wrapped in a field that grows with it. From the seventh line on it scrolls, and has a scroll
/// bar beside the text.
#[test]
fn a_long_value_shows_that_there_is_more_of_it() {
    use atmos::state::{Dialog, Field, Step, Target};
    let mut s = machine(Hub::Environment);
    s.ask(Dialog {
        title: "Change EDITOR".into(),
        body: String::new(),
        fields: vec![Field::new("value", "Value").long()],
        button: "Change".into(),
        danger: false,
        target: Target::Set(Metric::SystemHostname),
        step: Step::Asking,
    });
    let mut rt = app(s, (1040.0, 900.0));
    let bar = |rt: &Runtime<AppState>| {
        let end = "/dialog-value-area/scroll-bar/thumb-slot/thumb";
        let thumb = rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap();
        (thumb.fill.a > 0.0).then_some(thumb.rect)
    };
    let tall = |rt: &Runtime<AppState>| rect_of(rt, "/dialog-value-box")[3];
    let one = tall(&rt);
    write(&mut rt, &"/usr/share/folder:".repeat(8));
    let some = tall(&rt);
    assert!(some > one && bar(&rt).is_none(), "{some} after {one}, {:?}", bar(&rt));
    write(&mut rt, &"/usr/share/folder:".repeat(24));
    let ([x, _, w, h], boxed) = (bar(&rt).unwrap(), rect_of(&rt, "/dialog-value-box"));
    assert_eq!(boxed[3], one + 100.0, "it is six lines high at most");
    let text = rect_of(&rt, "/dialog-value-area/scroll/dialog-value");
    assert!(h > 0.0 && h < boxed[3] && x >= text[0] + text[2] && x + w <= boxed[0] + boxed[2]);
    // The text has moved on to where one types.
    assert!((text[1] + text[3] - (boxed[1] + boxed[3])).abs() < 6.0, "{text:?} in {boxed:?}");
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

/// A password can be looked at while it is typed, and is hidden again in the next dialog.
#[test]
fn a_password_can_be_shown() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2400.0));
    let reveal = "dialog-password-reveal";
    let name = |rt: &Runtime<AppState>| {
        let all = spoken(rt);
        let button = all.iter().find(|(node, _)| node["key"] == reveal).expect("a button that shows it");
        button.0["name"].as_str().unwrap_or_default().to_string()
    };
    press(&mut rt, "network.wifi_join button");
    assert!(rt.find("dialog-name-reveal").is_none(), "a name is no secret");
    write(&mut rt, "Hidden");
    key(&mut rt, Key::Tab);
    write(&mut rt, "corect");
    settle(&mut rt);
    let shown = |rt: &Runtime<AppState>| rt.state.fields["dialog-password"].is_revealed();
    assert!(!shown(&rt) && name(&rt) == "Show password");
    press(&mut rt, reveal);
    assert!(shown(&rt) && name(&rt) == "Hide password");
    // Whoever typed there goes on.
    write(&mut rt, "!");
    settle(&mut rt);
    assert_eq!(rt.state.typed("dialog-password"), "corect!");
    assert!(!spoken(&rt).iter().any(|(node, _)| node.to_string().contains("corect!")), "it is read out");
    press(&mut rt, reveal);
    assert!(!shown(&rt) && name(&rt) == "Show password");
    // By key, and not in the next one.
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(shown(&rt));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    press(&mut rt, "network.wifi_join button");
    assert!(!shown(&rt) && name(&rt) == "Show password");
}

/// A folder is chosen in the desktop's own dialog, which starts where it is now. Only without one is
/// it typed.
#[test]
fn a_folder_is_chosen_not_typed() {
    let change = "capture.screenshot_folder button";
    let folder = std::env::temp_dir().join(format!("atmos-folder-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut s = machine(Hub::Capture);
    // It isn't there yet, but the one it would be in is.
    let now = folder.join("Shots").display().to_string();
    s.metrics.put(Metric::CaptureScreenshotFolder, single(State::Ok, Value::Text(now.clone())));
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, change);
    let (kind, options) = rt.file_dialog().expect("it asks for a folder");
    assert_eq!((kind, options.directory.as_ref()), (rune::FileDialogKind::Folder, Some(&folder)));
    std::fs::remove_dir(&folder).unwrap();
    assert!(texts(&rt).iter().all(|t| t != "New value"));

    // Another press does nothing while it is open.
    press(&mut rt, change);
    assert!(rt.state.overlay.is_none());
    // Nor does the folder that it is already, or none.
    for chosen in [Some(now.into()), None] {
        rt.resolve_file_dialog(chosen).unwrap();
        settle(&mut rt);
        assert!(rt.state.metrics.attempt(Metric::CaptureScreenshotFolder).is_none());
        press(&mut rt, change);
    }
    rt.resolve_file_dialog(Some("/data/my shots".into())).unwrap();
    settle(&mut rt);
    let want = json!({"op": "metrics.set", "key": "capture.screenshot_folder", "value": "/data/my shots"});
    assert_eq!(asked(&mut rt), want);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));

    // The desktop refuses, as here a second one.
    press(&mut rt, change);
    rt.state.choosing = false;
    press(&mut rt, change);
    assert!(matches!(&rt.state.overlay, Some(Overlay::Dialog(dialog)) if dialog.fields.len() == 1));
    assert!(
        texts(&rt).iter().any(|t| t.ends_with("Enter the path of a folder, for example ~/Pictures.")),
        "{:?}",
        texts(&rt)
    );
}

/// Where a path has to be typed, the dialog says why, which files fit, and how a path is written.
#[test]
fn a_typed_path_is_explained() {
    for (hub, button, says) in [
        (Hub::Omafile, "omafile.use button", "Enter the path of a .md file, for example ~/example.md."),
        (
            Hub::Accounts,
            "accounts.set_picture button",
            "a .png, .jpg, .jpeg, or .webp file, for example ~/example.png.",
        ),
        (Hub::Omafile, "omafile.save button", "Enter where to save the file."),
    ] {
        let mut rt = app(machine(hub), (560.0, 900.0));
        // The desktop refuses, as here a second one.
        press(&mut rt, button);
        rt.state.choosing = false;
        press(&mut rt, button);
        let said = texts(&rt).into_iter().find(|t| t.contains("didn't open")).unwrap_or_else(|| panic!("{button}"));
        assert!(said.ends_with(says), "{said}");
        // An example is on one line.
        let drawn = rt
            .elements()
            .into_iter()
            .find(|e| e.path.ends_with("/dialog/body-area/body/held/about/text"))
            .and_then(|e| e.text)
            .unwrap();
        assert!(!drawn.contains("~/") || drawn.contains("~/\u{2060}example."), "{drawn:?}");
    }
}

/// The keyboard doesn't stay in the path that was typed for a settings file, which would keep Ctrl+Z from it.
#[test]
fn a_typed_settings_file_can_be_taken_back() {
    let mut rt = app(machine(Hub::Omafile), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    // The desktop refuses, as here a second one.
    press(&mut rt, "omafile.use button");
    rt.state.choosing = false;
    press(&mut rt, "omafile.use button");
    write(&mut rt, "/data/omafile.md");
    press(&mut rt, "dialog-accept");
    asked(&mut rt);
    for (n, said) in [(1, "windows.border"), (2, "1 setting changed.")] {
        rt.state.metrics.answer(1_000_000 + n, Ok(said.into()));
        rt.invalidate();
        settle(&mut rt);
        if n == 1 {
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&mut rt)["value"]["check"], false);
        }
    }
    assert!(rt.state.overlay.is_none() && rt.state.fields.is_empty(), "{:?}", rt.state.fields.keys());
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "profiles.restore");
}

/// A settings file can change dozens of settings at once, so first it is told which, and nothing is changed before
/// somebody agrees. So it is for a path that was typed.
#[test]
fn a_settings_file_tells_what_it_would_change() {
    let choose = "omafile.use button";
    let sent = |check: bool| json!({"op": "actions.run", "key": "omafile.use", "value": {"file": "/data/omafile.md", "check": check}});
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t.contains(what));
    for typed in [false, true] {
        let open = || {
            let mut rt = app(machine(Hub::Omafile), (560.0, 900.0));
            rt.poll = Some(atmos::live::poll);
            press(&mut rt, choose);
            if typed {
                rt.state.choosing = false;
                press(&mut rt, choose);
                rt.state.field("dialog-file").text = "/data/omafile.md".into();
                press(&mut rt, "dialog-accept");
            } else {
                rt.resolve_file_dialog(Some("/data/omafile.md".into())).unwrap();
            }
            settle(&mut rt);
            assert_eq!(asked(&mut rt), sent(true));
            rt
        };
        let answered = |differs: &str| {
            let mut rt = open();
            rt.state.metrics.answer(1_000_001, Ok(differs.into()));
            rt.invalidate();
            settle(&mut rt);
            rt
        };
        let mut rt = answered("appearance.theme windows.border");
        assert!(says(&rt, "Load the settings from omafile.md?"), "{:?}", texts(&rt));
        assert!(says(&rt, "This changes 2 settings: Theme in Appearance and Border in Windows."), "{:?}", texts(&rt));
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.label);
        assert_eq!(focused.as_deref(), Some("Cancel"), "typed: {typed}");
        assert!(
            rt.state.metrics.unsent.is_empty() && !texts(&rt).iter().any(|t| t == "appearance.theme windows.border")
        );
        press(&mut rt, "dialog-accept");
        let mut used = asked(&mut rt);
        assert!(used["value"].as_object_mut().unwrap().remove("as").is_some(), "{used}");
        assert_eq!(used, sent(false));
        rt.state.metrics.answer(1_000_002, Ok("2 settings changed.".into()));
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && says(&rt, "2 settings changed."), "{:?}", texts(&rt));

        // Whoever doesn't agree has nothing changed.
        let mut rt = answered("windows.border");
        assert!(says(&rt, "This changes 1 setting: Border in Windows."));
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());

        // Of many it tells the pages.
        let many =
            "appearance.theme appearance.font windows.gaps_in windows.gaps_out windows.border bar.position idle.lock";
        assert!(says(&answered(many), "This changes 7 settings in Appearance, Windows, Bar, and Idle."));

        // Nothing to do is no question.
        let rt = answered("");
        assert!(
            rt.state.overlay.is_none() && says(&rt, "Nothing in this file would change your settings."),
            "{:?}",
            texts(&rt)
        );

        let mut rt = open();
        rt.state.metrics.answer(1_000_001, Err("/data/omafile.md is not an Omafile".into()));
        rt.invalidate();
        settle(&mut rt);
        assert!(says(&rt, "/data/omafile.md is not an Omafile") && rt.state.checking.is_none(), "{:?}", texts(&rt));
        assert_eq!(rt.state.overlay.is_some(), typed);
    }
}

/// Settings that a file or a profile couldn't change are told by the names on their pages, and not as if all went
/// well. Whoever has gone to another page is told there, for as long as it takes to see it.
#[test]
fn settings_that_did_not_change_are_told() {
    let said = "2 settings changed. Couldn't change windows.gaps_out, windows.border: the change had no effect. \
                Couldn't change security.firewall, \"Hello, you\": not allowed in settings files and profiles.";
    let told = "2 settings changed. Couldn't change Outer gaps and Border in Windows: the change had no effect.";
    for (hub, button) in [(Hub::Omafile, "omafile.use button"), (Hub::Profiles, "list profiles.saved Night button 0")] {
        for leaves in [false, true] {
            let mut rt = app(machine(hub), (1040.0, 900.0));
            rt.poll = Some(atmos::live::poll);
            press(&mut rt, button);
            if hub == Hub::Omafile {
                rt.resolve_file_dialog(Some("/data/omafile.md".into())).unwrap();
                settle(&mut rt);
                asked(&mut rt);
                rt.state.metrics.answer(1_000_001, Ok("windows.border".into()));
                rt.invalidate();
                settle(&mut rt);
                press(&mut rt, "dialog-accept");
            }
            asked(&mut rt);
            if leaves {
                rt.state.open(Hub::Home);
            }
            let id = if hub == Hub::Omafile { 1_000_002 } else { 1_000_001 };
            rt.state.metrics.answer(id, Ok(said.into()));
            rt.invalidate();
            settle(&mut rt);
            let line = rt
                .elements()
                .into_iter()
                .find(|e| e.text.as_deref().is_some_and(|t| crate::plain(t).starts_with(told)));
            let line = line.unwrap_or_else(|| panic!("{hub:?} {leaves}: {:?}", texts(&rt)));
            assert!(crate::plain(line.text.as_deref().unwrap()).contains("Firewall in Security"), "{:?}", line.text);
            assert_eq!(rt.state.toasts.len(), usize::from(leaves));
            assert!(rt.state.toasts.iter().all(|toast| toast.failed && toast.until.is_none()));
        }
    }
}

/// How it went with a file that was chosen is told in the row of its button.
#[test]
fn what_became_of_a_chosen_file_is_told() {
    for (hub, action) in [
        (Hub::Diagnostics, "diagnostics.save"),
        (Hub::Omafile, "omafile.save"),
        (Hub::Appearance, "appearance.add_wallpaper"),
        (Hub::Accounts, "accounts.set_picture"),
    ] {
        for (answer, says) in [
            (Ok("Saved to /data/a.md".to_string()), "Saved to /data/a.md"),
            (Err("access to /data was denied".to_string()), "Access to /data was denied."),
        ] {
            let mut rt = app(machine(hub), (1040.0, 4000.0));
            rt.poll = Some(atmos::live::poll);
            press(&mut rt, &format!("{action} button"));
            rt.resolve_file_dialog(Some("/data/a.md".into())).unwrap();
            settle(&mut rt);
            assert_eq!(asked(&mut rt)["key"], action);
            rt.state.metrics.answer(1_000_001, answer);
            rt.invalidate();
            settle(&mut rt);
            assert_eq!(texts(&rt).iter().filter(|t| *t == says).count(), 1, "{action}: {:?}", texts(&rt));
        }
    }
}

/// What is wrong with a path that was typed is told at its field.
#[test]
fn a_wrong_path_is_marked() {
    let save = "omafile.save button";
    for why in [
        "~/shut/a.md doesn't exist",
        "access to ~/shut/a.md was denied",
        "access to ~/shut was denied",
        "choose a PNG, JPEG, or WebP picture",
    ] {
        let mut rt = app(machine(Hub::Omafile), (560.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        // The desktop refuses, as here a second one.
        press(&mut rt, save);
        rt.state.choosing = false;
        press(&mut rt, save);
        rt.state.field("dialog-file").text = "~/shut/a.md".into();
        press(&mut rt, "dialog-accept");
        rt.state.metrics.answer(1_000_001, Err(why.into()));
        rt.invalidate();
        settle(&mut rt);
        let Some(Overlay::Dialog(dialog)) = &rt.state.overlay else { panic!("it closed") };
        assert!(matches!(&dialog.step, Step::Refused(said, Some("file")) if said == why), "{why}");
    }
}

/// A report goes where one likes. Where the desktop has no dialog for files, the path is typed.
#[test]
fn a_report_is_saved_where_one_likes() {
    let save = "diagnostics.save button";
    let mut rt = app(machine(Hub::Diagnostics), (1040.0, 1600.0));
    press(&mut rt, save);
    let (kind, options) = rt.file_dialog().expect("it asks where");
    assert_eq!((kind, options.file_name.as_deref()), (rune::FileDialogKind::Save, Some("atmos-report.md")));
    rt.resolve_file_dialog(Some("/data/for Ann.md".into())).unwrap();
    settle(&mut rt);
    let want = |file: &str| json!({"op": "actions.run", "key": "diagnostics.save", "value": {"file": file}});
    assert_eq!(asked(&mut rt), want("/data/for Ann.md"));
    rt.state.metrics.answer(1_000_001, Ok("Saved to /data/for Ann.md".into()));

    // The desktop refuses, as here a second one.
    press(&mut rt, save);
    rt.state.choosing = false;
    press(&mut rt, save);
    assert!(texts(&rt).contains(&"Path".into()), "{:?}", texts(&rt));
    assert_eq!(rt.state.field("dialog-file").text, "~/atmos-report.md");
    // The name that is there can be used as it is.
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), want("~/atmos-report.md"));
}

/// A name without spaces is whole where one is asked about it: it tells which one is meant.
#[test]
fn a_long_word_breaks_in_a_dialog() {
    let word = "A".repeat(120);
    let mut s = machine(Hub::Home);
    s.ask(Dialog {
        title: format!("Forget {word}?"),
        body: format!("What needs {word} stops."),
        fields: Vec::new(),
        button: "Forget".into(),
        danger: true,
        target: Target::Set(Metric::SystemHostname),
        step: Step::Asking,
    });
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
    let mut rt = app(machine(Hub::Network), (1040.0, 1400.0));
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

/// A variable that is there already isn't lost without a word when one of its name is added.
#[test]
fn adding_a_variable_says_what_it_replaces() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 720.0));
    press(&mut rt, "environment.set button");
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let replaces = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t.contains("This replaces the current value"));
    write(&mut rt, "EDITO");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    write(&mut rt, "R");
    assert!(says(&rt, "This replaces the current value, “nvim”."), "{:?}", texts(&rt));
    assert!(says(&rt, "Replace"));
    // Another name is another variable.
    write(&mut rt, "S");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    key(&mut rt, Key::Escape);

    // To change one is to replace it: that needs no word.
    press(&mut rt, "list environment.variables OMARCHY_SCREENSHOT_DIR button 0");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    key(&mut rt, Key::Escape);

    // One that is new stays new, also when the list has it before the dialog is gone.
    press(&mut rt, "environment.set button");
    write(&mut rt, "NEW");
    key(&mut rt, Key::Tab);
    write(&mut rt, "1");
    press(&mut rt, "dialog-accept");
    let table = json!({"state": "ok", "at": 2, "rows": [{"mine": true, "secret": false, "name": "NEW", "value": "1"}]});
    rt.state.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("dialog-accept").is_some() && !replaces(&rt) && !says(&rt, "Replace"));
}

/// A web app needs a name and an address, and what is wrong with one of them is said below it.
#[test]
fn a_web_app_is_added_by_its_address() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "apps.add_web button");
    write(&mut rt, "Calendar");
    key(&mut rt, Key::Enter);
    let focused = |rt: &Runtime<AppState>, name: &str| rt.state.fields[&format!("dialog-{name}")].focused;
    assert!(rt.state.metrics.unsent.is_empty() && focused(&rt, "address"));
    write(&mut rt, "ftp://example.com");
    key(&mut rt, Key::Enter);
    let value = json!({"name": "Calendar", "address": "ftp://example.com"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.add_web", "value": value}));
    let answers = [
        ("the website address has to start with https:// or http://", "address"),
        ("there is already an app called Calendar", "name"),
        ("the name can't contain /", "name"),
    ];
    for (n, (why, about)) in (1..).zip(answers) {
        rt.state.metrics.answer(1_000_000 + n, Err(why.into()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(&mut rt);
        assert!(focused(&rt, about), "{why}: {:?}", texts(&rt));
        assert!(texts(&rt).iter().any(|t| plain(t).to_lowercase().contains(&why.to_lowercase())), "{:?}", texts(&rt));
        press(&mut rt, "dialog-accept");
        asked(&mut rt);
    }
}

/// The message may be left out. The time is typed like any other, and what is none is told before it is sent.
#[test]
fn a_reminder_needs_only_its_time() {
    let mut rt = app(machine(Hub::Notifications), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "notifications.add_reminder button");
    for (typed, why) in
        [("soon", "Type a time, such as 30 min, 1 h 20 min, or 14:30"), ("25 h", "The longest time is 24 h")]
    {
        *rt.state.field("dialog-time") = rune::TextEdit::new(typed);
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "dialog-accept");
        assert!(rt.state.fields["dialog-time"].focused, "{:?}", texts(&rt));
        assert!(texts(&rt).iter().any(|t| plain(t).contains(why)), "{:?}", texts(&rt));
    }
    *rt.state.field("dialog-time") = rune::TextEdit::new("2:30 pm");
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "dialog-accept");
    // It is the first that was sent.
    let sent = json!({"op": "actions.run", "key": "notifications.add_reminder", "value": {"time": "14:30"}});
    assert_eq!(asked(&mut rt), sent);
}

/// The new one is marked, also where another has the same message or it has none.
#[test]
fn a_new_reminder_is_marked_in_the_list() {
    let row = |unit: &str, message: &str| json!({"unit": unit, "message": message, "left": 300, "at": 1_798_170_300_000_i64, "clock": "8:25 AM"});
    let mut rt = app(machine(Hub::Notifications), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let mut rows = vec![row("a", "Tea"), row("b", "90 minute reminder")];
    for (n, unit, typed, called) in [(1, "c", "Tea", "Tea"), (2, "d", "", "5 minute reminder")] {
        let put = |rt: &mut Runtime<AppState>, rows: &[Json]| {
            rt.state
                .metrics
                .put(Metric::NotificationsReminders, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
            rt.invalidate();
            settle(rt);
            settle(rt);
        };
        put(&mut rt, &rows);
        press(&mut rt, "notifications.add_reminder button");
        write(&mut rt, "5");
        key(&mut rt, Key::Tab);
        write(&mut rt, typed);
        press(&mut rt, "dialog-accept");
        asked(&mut rt);
        rt.state.metrics.answer(1_000_000 + n, Ok(String::new()));
        rows.insert(0, row(unit, called));
        put(&mut rt, &rows);
        assert_eq!(rt.state.sought, Some(format!("list notifications.reminders {unit}")));
        assert!(announced(&rt).contains(&format!("{called} was added to the list")), "{:?}", announced(&rt));
    }
}

/// A field shows an example of what to type, also to a screen reader, and one that tells enough by its label none.
#[test]
fn an_empty_field_shows_an_example() {
    let examples = |hub: Hub, button: &str| {
        let mut rt = app(machine(hub), (560.0, 720.0));
        press(&mut rt, button);
        let said = rt.accessibility_json().to_string();
        let all = said.split("\"placeholder\":\"").skip(1).filter_map(|rest| rest.split('"').next());
        all.filter(|text| text.starts_with("For example")).map(str::to_string).collect::<Vec<_>>()
    };
    let terminal = examples(Hub::Applications, "apps.add_terminal button");
    assert_eq!(terminal, ["For example, System monitor", "For example, btop"]);
    assert_eq!(examples(Hub::Profiles, "profiles.save button"), ["For example, Work"]);
    assert!(examples(Hub::Network, "network.wifi_join button").is_empty());
}

/// A terminal app needs a name and a command, and goes the way of a web app: it is shown, and can be taken back.
#[test]
fn a_terminal_app_is_added_by_its_command() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "apps.add_terminal button");
    write(&mut rt, "Containers");
    key(&mut rt, Key::Enter);
    write(&mut rt, "lazydoker");
    key(&mut rt, Key::Enter);
    let value = json!({"name": "Containers", "command": "lazydoker"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.add_terminal", "value": value}));
    let why = "the command starts with lazydoker, which isn't an installed program";
    rt.state.metrics.answer(1_000_001, Err(why.into()));
    rt.state.tell(1.0);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.fields["dialog-command"].focused, "{:?}", texts(&rt));
    assert!(texts(&rt).iter().any(|t| plain(t).to_lowercase().contains(why)), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    asked(&mut rt);
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.overlay.is_none());
    press(&mut rt, "take-back");
    let uninstall = json!({"op": "actions.run", "key": "apps.uninstall", "value": {"id": "Containers"}});
    assert_eq!(asked(&mut rt), uninstall);
}

/// Saving under the name of a profile that is there updates that one, and says so first.
#[test]
fn saving_a_profile_again_replaces_it() {
    let mut rt = app(machine(Hub::Profiles), (1040.0, 720.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let sent = |action: &str, name: &str| json!({"op": "actions.run", "key": action, "value": {"name": name}});
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Days");
    assert!(!says(&rt, "Replace"));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), sent("profiles.save", "Days"));
    rt.state.metrics.answer(1_000_001, Err("the disk is full".into()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);

    key(&mut rt, Key::End);
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(says(&rt, "This replaces the profile with the same name.") && says(&rt, "Replace"), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), sent("profiles.update", "Day"));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("dialog-accept").is_none(), "it is done, so the dialog is gone");
}

/// Why a dialog was refused stands at the field that it is about, which gets the keyboard.
#[test]
fn a_refusal_stands_at_its_field() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let fields = ["dialog-name", "dialog-value"];
    let red = |rt: &Runtime<AppState>| {
        let wrong =
            |(node, _): &(Json, bool)| node["states"].as_array().is_some_and(|all| all.contains(&json!("invalid")));
        let all: Vec<_> = spoken(rt).into_iter().filter(wrong).map(|(node, _)| node["name"].clone()).collect();
        ["Name", "Value"].map(|name| all.contains(&json!(name)))
    };
    let typed_in = |rt: &Runtime<AppState>| fields.map(|key| rt.state.fields[key].focused);
    let cases = [
        ("a name can only contain letters, digits, and underscores", [true, false]),
        ("LD_PRELOAD is left alone: a wrong value could keep the desktop from starting", [true, false]),
        ("the disk is full", [false, false]),
        ("a namesake runs already", [false, false]),
    ];
    for (i, (reason, at)) in cases.into_iter().enumerate() {
        press(&mut rt, "environment.set button");
        write(&mut rt, "LD_PRELOAD");
        key(&mut rt, Key::Tab);
        write(&mut rt, "x");
        key(&mut rt, Key::Enter);
        rt.state.metrics.answer(1_000_001 + i as u32, Err(reason.into()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(red(&rt), at, "{reason}");
        assert_eq!(typed_in(&rt), if at[0] { [true, false] } else { [false, true] }, "{reason}");
        let (why, value) = (rect_of(&rt, "/problem"), rect_of(&rt, "/dialog-value-field"));
        assert_eq!(why[1] < value[1], at[0], "{reason}: {why:?} and {value:?}");
        // Typing goes on there, and takes it back.
        write(&mut rt, "Y");
        assert_eq!(rt.state.typed(fields[usize::from(!at[0])]), if at[0] { "LD_PRELOADY" } else { "xY" });
        assert!(red(&rt) == [false, false] && !rt.elements().iter().any(|e| e.path.ends_with("/problem")));
        press(&mut rt, "dialog-cancel");
    }
}

/// Joining a network by its name leads to what has to be put right: the name, or the password.
#[test]
fn joining_says_which_field_is_wrong() {
    let (name, password) = (Some("dialog-name"), Some("dialog-password"));
    for (reason, about) in [
        ("no network called My Home is in range", name),
        ("the password must be 8 to 63 characters long", password),
        ("the password is incorrect", password),
        ("a password is required for this network", password),
        ("no network called My Homes is in range", None),
        ("the network didn't respond. It may be too far away", None),
    ] {
        let mut rt = app(machine(Hub::Network), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, "network.wifi_join button");
        write(&mut rt, "My Home");
        key(&mut rt, Key::Tab);
        write(&mut rt, "password");
        key(&mut rt, Key::Enter);
        rt.state.metrics.answer(1_000_001, Err(reason.into()));
        rt.invalidate();
        settle(&mut rt);
        let wrong =
            |(node, _): &(Json, bool)| node["states"].as_array().is_some_and(|all| all.contains(&json!("invalid")));
        assert_eq!(spoken(&rt).iter().filter(|node| wrong(node)).count(), usize::from(about.is_some()), "{reason}");
        // Whoever was in the password stays there if it is about neither.
        let on = ["dialog-name", "dialog-password"].into_iter().find(|key| rt.state.fields[*key].focused);
        assert_eq!(on, about.or(password), "{reason}");
        let above = rect_of(&rt, "/problem")[1] < rect_of(&rt, "/dialog-password-field")[1];
        assert_eq!(above, about == name, "{reason}");
        assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("My Home", "password"));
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

/// A press on the name of a field goes to the field, after what is there. Tab selects that, to be typed
/// over.
#[test]
fn a_field_is_entered_by_its_name_and_by_tab() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 1600.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "environment.set button");
    write(&mut rt, "EDITOR");
    let on = |rt: &Runtime<AppState>| -> Vec<String> {
        rt.state.fields.iter().filter(|(_, edit)| edit.focused).map(|(key, _)| key.clone()).collect()
    };
    for (field, typed) in [("dialog-value", "helix"), ("dialog-name", "S")] {
        let [x, y, w, h] = rect_of(&rt, &format!("/{field}-field/label"));
        rt.pointer_down(x + w / 2.0, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x + w / 2.0, y + h / 2.0);
        settle(&mut rt);
        assert_eq!(on(&rt), [field]);
        write(&mut rt, typed);
    }
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-value")), ("EDITORS", "helix"));

    key(&mut rt, Key::Tab);
    assert_eq!((on(&rt), rt.state.fields["dialog-value"].selected()), (vec!["dialog-value".to_string()], "helix"));
    write(&mut rt, "vim");
    assert_eq!(rt.state.typed("dialog-value"), "vim");
    // Only what the keyboard comes to: what it leaves is as it was typed.
    rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!((on(&rt), rt.state.fields["dialog-name"].selected()), (vec!["dialog-name".to_string()], "EDITORS"));
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-value")), ("EDITORS", "vim"));
}

/// The search is typed over, too, by who comes back to it with Tab.
#[test]
fn tab_selects_what_was_searched_for() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "search");
    write(&mut rt, "sound");
    assert_eq!(rt.state.search.selected(), "");
    let tab = |rt: &mut Runtime<AppState>, shift| {
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
    };
    tab(&mut rt, false);
    assert!(!rt.state.search.focused);
    tab(&mut rt, true);
    assert!(rt.state.search.focused);
    assert_eq!(rt.state.search.selected(), "sound");
    write(&mut rt, "disks");
    assert_eq!(rt.state.search.text, "disks");
}

/// Whatever a slider says its value is can be typed for it, so the arrows go on from there.
#[test]
fn a_slider_can_read_what_it_says() {
    use atmos::scale::{Scale, read};
    for metric in Metric::ALL.iter().copied().filter(|metric| metric.range().is_some()) {
        let scale = Scale::of(metric);
        let (mut at, mut seen) = (scale.min, 0);
        loop {
            let said = atmos::pages::write(metric, &Value::Number(at));
            let next = scale.stepped(at, 1.0);
            let heard = read(metric, &said).unwrap_or(f64::NAN);
            assert_eq!(scale.stepped(heard, 1.0), next, "{metric:?} says {said:?} for {at}, and hears {heard}");
            if next == at || seen > 2000 {
                break;
            }
            (at, seen) = (next, seen + 1);
        }
    }
}

/// Where the value of a slider is typed, the arrows take it up and down as they do the slider, from what
/// is typed there. It is set only once it is accepted.
#[test]
fn arrows_step_a_number_that_is_typed() {
    let metric = Metric::WindowsGapsIn;
    let mut rt = app(machine(Hub::Windows), (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.state.metrics.put(metric, single(State::Ok, Value::Number(5.0)));
    rt.state.ask_value(&metric.into(), "Inner gaps");
    rt.invalidate();
    settle(&mut rt);
    let step = |rt: &mut Runtime<AppState>, to: Key, shift, said: &str| {
        rt.key(KeyEvent { key: to, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
        assert_eq!((rt.state.typed("dialog-value"), rt.state.fields["dialog-value"].selected()), (said, said));
        assert!(rt.state.metrics.unsent.is_empty());
    };
    step(&mut rt, Key::Up, false, "6 px");
    step(&mut rt, Key::Down, false, "5 px");
    step(&mut rt, Key::Up, true, "15 px");
    step(&mut rt, Key::PageDown, false, "5 px");
    step(&mut rt, Key::PageDown, false, "0 px");
    // Typing goes on from there, and so do they from what was typed. What was wrong with it is over.
    write(&mut rt, "999");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(texts(&rt).contains(&"The highest value is 40 px.".to_string()));
    step(&mut rt, Key::Down, false, "40 px");
    assert!(!texts(&rt).contains(&"The highest value is 40 px.".to_string()));
    write(&mut rt, "twelve");
    step(&mut rt, Key::Up, false, "6 px");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], json!(6.0));

    // A name is no number.
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "system.hostname button");
    let had = rt.state.typed("dialog-value").to_string();
    key(&mut rt, Key::Up);
    assert_eq!(rt.state.typed("dialog-value"), had);
}

/// The field that is typed in keeps its place and size as its edge gets stronger, in a sharp window too.
#[test]
fn a_field_stays_put_as_it_is_typed_in() {
    for scale in [1.0, 2.0] {
        let env = rune::Env::new(true, scale);
        let mut rt = Runtime::new(machine(Hub::Network), atmos::ui::view, (1040.0, 900.0), env);
        settle(&mut rt);
        press(&mut rt, "network.wifi_join button");
        let place = |rt: &Runtime<AppState>| {
            ["/dialog-name-box", "/dialog-name", "/dialog-password-box"].map(|end| rect_of(rt, end))
        };
        let first = place(&rt);
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(place(&rt), first, "at {scale}");
    }
}

/// A number that is typed another way than the page writes it is still the same. Setting it again would ask for
/// the password for nothing.
#[test]
fn the_same_number_is_not_set_again() {
    for (metric, hub, now, typed, sets) in [
        (Metric::TweaksDirtyRatio, Hub::Tweaks, 20.0, "20", false),
        (Metric::TweaksDirtyRatio, Hub::Tweaks, 20.0, "20,0 %", false),
        (Metric::TweaksFileWatches, Hub::Tweaks, 524_288.0, "524288", false),
        (Metric::IdleLock, Hub::Idle, 600.0, "10", false),
        (Metric::TweaksDirtyRatio, Hub::Tweaks, 20.0, "21", true),
        // The slider has nothing nearer to this, but it isn't the same.
        (Metric::IdleLock, Hub::Idle, 610.0, "10 min", true),
    ] {
        let mut rt = app(machine(hub), (1040.0, 1200.0));
        rt.state.metrics.put(metric, single(State::Ok, Value::Number(now)));
        rt.state.ask_value(&metric.into(), "Value");
        rt.invalidate();
        settle(&mut rt);
        write(&mut rt, typed);
        assert_eq!(rt.state.typed("dialog-value"), typed);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.metrics.unsent.iter().any(|a| a["key"] == metric.name()), sets, "{typed} for {now}");
        assert_eq!(rt.state.overlay.is_some(), sets, "{typed}");
    }
}

/// All of a search path can be seen while a part of it is changed, and one key doesn't replace it all. It has one
/// line, whatever is pasted, and its field has the keys of the others.
#[test]
fn a_long_value_can_be_seen_whole() {
    let paths: Vec<_> = (0..12).map(|i| format!("/usr/lib/one-of-many-{i}")).collect();
    let long = paths.join(":");
    let open = |value: &str| {
        let mut s = machine(Hub::Environment);
        let rows = [json!({"name": "LIBRARIES", "value": value, "mine": true, "secret": false})];
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::EnvironmentVariables, table);
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, "list environment.variables LIBRARIES button 0");
        rt
    };
    let high = |rt: &Runtime<AppState>| rect_of(rt, "/dialog-value-box")[3];
    let now = |rt: &Runtime<AppState>| rt.state.typed("dialog-value").to_string();

    // What fits is typed over, as in the other fields, and its field is as high as they are.
    let mut rt = open("/usr/lib/one");
    assert_eq!((high(&rt), rt.state.fields["dialog-value"].selected()), (28.0, "/usr/lib/one"));
    write(&mut rt, "x");
    assert_eq!(now(&rt), "x");

    let mut rt = open(&long);
    let lines = high(&rt);
    assert!((68.0..=128.0).contains(&lines), "{lines}");
    write(&mut rt, "x");
    assert_eq!(now(&rt), format!("{long}x"));

    let shift = Mods { shift: true, ..Mods::default() };
    rt.key(KeyEvent { key: Key::Enter, mods: shift });
    settle(&mut rt);
    rt.paste(":/a\n:/b\r\n:/c\n");
    settle(&mut rt);
    write(&mut rt, "y");
    assert_eq!(now(&rt), format!("{long}x:/a:/b:/cy"));

    // It scrolls once it would take too much of the window.
    rt.paste(format!(":{long}").repeat(4));
    settle(&mut rt);
    assert_eq!(high(&rt), 128.0);
    let all = now(&rt);
    key(&mut rt, Key::Tab);
    settle(&mut rt);
    assert_eq!((now(&rt), rt.state.fields["dialog-value"].focused), (all.clone(), false));

    rt.key(KeyEvent { key: Key::Tab, mods: shift });
    settle(&mut rt);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    let value = json!({"name": "LIBRARIES", "value": all});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "environment.set", "value": value}));
}

/// What was just added is marked in its list and in view, wherever that puts it.
#[test]
fn what_was_added_is_shown() {
    let apps = |names: &[String]| {
        let row = |name: &String| json!({"id": name, "name": name, "comment": "", "source": "", "icon": "", "at_login": false});
        Reading { rows: names.iter().map(row).collect(), ..reading(State::Ok, []) }
    };
    for (count, height) in [(8, 1400.0), (30, 700.0), (80, 700.0)] {
        let names: Vec<String> = (0..count).map(|n| format!("App {n:02}")).collect();
        let mut rt = app(machine(Hub::Applications), (1040.0, height));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.put(Metric::AppsInstalled, apps(&names));
        press(&mut rt, "apps.add_web button");
        write(&mut rt, "Zoo");
        key(&mut rt, Key::Enter);
        write(&mut rt, "example.com");
        key(&mut rt, Key::Enter);
        asked(&mut rt);
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.sought.is_none(), "{count}: it isn't there yet");
        let before = rt.state.scrolled.get()[0];
        rt.state.metrics.put(Metric::AppsInstalled, apps(&[names, vec!["Zoo".into()]].concat()));
        rt.invalidate();
        settle(&mut rt);
        settle(&mut rt);
        assert_eq!(rt.state.sought.as_deref(), Some("list apps.installed Zoo"), "{count}");
        let [_, y, _, h] = rect_of(&rt, "/list apps.installed Zoo");
        assert!(y > 46.0 && y + h < height, "{count}: {y}");
        assert_eq!(rt.state.scrolled.get()[0] == before, count == 8, "{count}: it scrolls only if it has to");
        assert_eq!(rt.state.focused.as_deref(), Some("apps.add_web button"));
        assert!(announced(&rt).contains(&"Zoo was added to the list".to_string()), "{:?}", announced(&rt));
    }
}

/// Several may have the same name, and then the one that was added is marked. Nothing is if it was refused, though
/// its name is there.
#[test]
fn what_was_added_is_told_from_others_of_its_name() {
    let shows = |rt: &mut Runtime<AppState>, metric: Metric, rows: &[Json]| {
        rt.state.metrics.put(metric, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
        rt.invalidate();
        settle(rt);
        settle(rt);
        rt.state.sought.clone()
    };
    let answers = |rt: &mut Runtime<AppState>, n: u32, answer: Result<String, String>| {
        asked(rt);
        rt.state.metrics.answer(1_000_000 + n, answer);
        rt.invalidate();
        settle(rt);
    };

    let hook = |path: &str| json!({"path": path, "name": "10-lamp.sh", "event": path.split('.').next(), "on": true});
    let mut rows = vec![hook("font-set.d/10-lamp.sh")];
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    shows(&mut rt, Metric::HooksScripts, &rows);
    for (n, event, answer) in [(1, "font-set", Err("it exists".to_string())), (2, "theme-set", Ok(String::new()))] {
        press(&mut rt, "hooks.add-trigger");
        press(&mut rt, &format!("option-{event}"));
        rt.resolve_file_dialog(Some("/data/10-lamp.sh".into())).unwrap();
        settle(&mut rt);
        assert_eq!(rt.state.sought, None, "{event}: it isn't known yet");
        answers(&mut rt, n, answer);
        assert_eq!(rt.state.sought, None, "{event}");
    }
    rows.push(hook("theme-set.d/10-lamp.sh"));
    let sought = shows(&mut rt, Metric::HooksScripts, &rows);
    assert_eq!(sought.as_deref(), Some("list hooks.scripts theme-set.d/10-lamp.sh"));
    assert!(announced(&rt).contains(&"Lamp was added to the list".to_string()), "{:?}", announced(&rt));

    let shortcut = |keys: &str| json!({"id": keys, "keys": keys, "does": "Files", "also": "", "command": "nautilus"});
    let sequence = |keys: &str| json!({"keys": keys, "text": "Files", "own": true});
    for (hub, metric, action, typed, rows, row) in [
        (
            Hub::Keybindings,
            Metric::KeysShortcuts,
            "keys.add_shortcut",
            &["shift super f", "Files", "nautilus"][..],
            [shortcut("Super + F"), shortcut("Super + Shift + F")],
            "list keys.shortcuts Super + Shift + F",
        ),
        (
            Hub::Input,
            Metric::InputCompose,
            "input.add_compose",
            &["SPACE f", "Files"][..],
            [sequence("f i"), sequence("Space f")],
            "list input.compose Space f",
        ),
    ] {
        let mut rt = app(machine(hub), (1040.0, 3000.0));
        rt.poll = Some(atmos::live::poll);
        shows(&mut rt, metric, &rows[..1]);
        press(&mut rt, &format!("{action} button"));
        for (i, text) in typed.iter().enumerate() {
            if i > 0 {
                key(&mut rt, Key::Tab);
            }
            write(&mut rt, text);
        }
        press(&mut rt, "dialog-accept");
        answers(&mut rt, 1, Ok(String::new()));
        assert_eq!(rt.state.sought, None, "{hub:?}: only the other is there");
        assert_eq!(shows(&mut rt, metric, &rows).as_deref(), Some(row));
    }
}

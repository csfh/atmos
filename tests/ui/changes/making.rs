//! Making a change, and how it went.

use crate::{
    announced, app, asked, key, machine, plain, press, reading, rect_of, settle, single, spoken, texts, write,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Toast;
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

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

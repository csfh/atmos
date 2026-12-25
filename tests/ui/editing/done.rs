//! What is added, changed and removed from a menu.

use super::{can, right_click, window};
use crate::{app, asked, key, machine, plain, press, reading, settle, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// A shortcut that opens an app needs only its keys, and says at once when they are taken.
#[test]
fn an_app_gets_a_shortcut_from_its_menu() {
    let app = |id: &str, name: &str| json!({"id": id, "name": name, "comment": "", "source": "", "icon": "", "at_login": false});
    let (mut rt, _) = window(Hub::Applications, (560.0, 900.0));
    let rows = vec![app("firefox", "Firefox"), app("Jo's Games", "Games")];
    rt.state.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    let commands = [
        ("firefox", "Firefox", "uwsm-app -- gtk-launch -- firefox.desktop"),
        ("Jo's Games", "Games", r"uwsm-app -- gtk-launch -- 'Jo'\''s Games.desktop'"),
    ];
    for (n, (id, name, command)) in commands.into_iter().enumerate() {
        assert!(!rt.state.followed_metrics().contains(&Metric::KeysShortcuts));
        right_click(&mut rt, &format!("list apps.installed {id}"));
        let at = can(&rt).iter().position(|does| does == "Add shortcut").expect("no such item");
        press(&mut rt, &format!("offer-{at}"));
        assert!(texts(&rt).contains(&format!("Add a shortcut for {name}")), "{:?}", texts(&rt));
        assert!(rt.state.followed_metrics().contains(&Metric::KeysShortcuts));
        let taken = json!({"id": "Super + W", "keys": "Super + W", "does": "Close window", "also": ""});
        rt.state.metrics.put(Metric::KeysShortcuts, Reading { rows: vec![taken], ..reading(State::Ok, []) });
        write(&mut rt, "super w");
        assert!(texts(&rt).iter().any(|t| t.contains("is in use already")), "{:?}", texts(&rt));
        key(&mut rt, Key::Backspace);
        write(&mut rt, "g");
        press(&mut rt, "dialog-accept");
        // Beside it, the window may ask to follow other readings.
        let mut all = std::mem::take(&mut rt.state.metrics.unsent);
        all.retain(|sent| sent["op"] == "actions.run");
        assert_eq!(all.len(), 1, "{all:?}");
        assert_eq!(all[0]["value"], json!({"keys": "super g", "name": name, "command": command}));
        rt.state.metrics.answer(1_000_001 + n as u32, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.overlay.is_none());
        let said = format!("Super + G was added as a shortcut for {name}");
        assert!(texts(&rt).contains(&said), "{:?}", texts(&rt));
        rt.state.metrics.unsent.clear();
    }
}

/// An app is uninstalled from the menu of its row, after a question that says how that goes.
#[test]
fn an_app_can_be_uninstalled() {
    let app = |id: &str, way: Option<&str>| {
        let mut row = json!({"id": id, "name": id, "comment": "", "source": "", "icon": "", "at_login": false});
        if let Some(way) = way {
            row["uninstalls"] = json!(way);
        }
        row
    };
    let (mut rt, _) = window(Hub::Applications, (560.0, 900.0));
    let rows = vec![
        app("firefox", Some("package")),
        app("Mail", Some("web app")),
        app("Docker", Some("terminal app")),
        app("org.x.Paint", Some("Flatpak app")),
        app("battlenet", Some("launcher")),
        app("notes", None),
    ];
    rt.state.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    for (id, asks) in [
        ("firefox", Some("terminal window")),
        ("Mail", Some("data on the website stay")),
        ("Docker", Some("program it opens stays")),
        ("org.x.Paint", Some("own data stays")),
        ("battlenet", Some("Nothing else is removed")),
        ("notes", None),
    ] {
        right_click(&mut rt, &format!("list apps.installed {id}"));
        let does = can(&rt);
        let Some(at) = does.iter().position(|does| does == "Uninstall" || does == "Remove launcher") else {
            assert!(asks.is_none(), "{id}: {does:?}");
            key(&mut rt, Key::Escape);
            settle(&mut rt);
            continue;
        };
        assert_eq!(at + 1, does.len(), "what takes something away comes last: {does:?}");
        let color = |i: usize| {
            let end = format!("offer-{i}/name");
            rt.elements().into_iter().find(|e| e.path.ends_with(&end)).and_then(|e| e.text_color).expect("no words")
        };
        assert!((0..at).all(|i| color(i) == color(0)) && color(at) != color(0), "only that is in red: {does:?}");
        press(&mut rt, &format!("offer-{at}"));
        assert!(rt.state.metrics.unsent.is_empty());
        let says = texts(&rt);
        let title = if id == "battlenet" { "Remove the launcher of battlenet?" } else { &format!("Uninstall {id}?") };
        assert!(says.iter().any(|said| said == title), "{says:?}");
        assert!(says.iter().any(|t| plain(t).contains(asks.unwrap())), "{says:?}");
        press(&mut rt, "dialog-accept");
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.uninstall", "value": {"id": id}}));
    }
}

/// Keys that are in use are refused at their field. Only a shortcut that was added here can be changed or removed.
#[test]
fn a_shortcut_is_added_changed_and_removed() {
    let mut s = machine(Hub::Keybindings);
    let row = |keys: &str, does: &str| json!({"id": keys, "keys": keys, "does": does, "also": ""});
    let mut own = row("Super + Y", "Notes");
    own["command"] = json!("foot nvim notes.md");
    let rows = json!({"state": "ok", "rows": [row("Super + W", "Close window"), own]});
    s.metrics.put(Metric::KeysShortcuts, serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let top = |key: &str| rt.find(key).unwrap().1;
    assert!(top("list keys.shortcuts Super + Y") < top("list keys.shortcuts Super + W"));
    assert!(rt.find("list keys.shortcuts Super + W button 0").is_none());

    press(&mut rt, "list keys.shortcuts Super + Y button 0");
    // Its own keys are no trouble. Others that do something are, before anything is asked for.
    let says = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Super + W is in use already: Close window.");
    assert!(!texts(&rt).iter().any(|t| t.contains("in use already")), "{:?}", texts(&rt));
    write(&mut rt, "win+w");
    assert!(says(&rt), "{:?}", texts(&rt));
    key(&mut rt, Key::Backspace);
    write(&mut rt, "y");
    assert!(!says(&rt));
    press(&mut rt, "dialog-command");
    write(&mut rt, "!");
    press(&mut rt, "dialog-accept");
    let value = json!({"was": "Super + Y", "keys": "win+y", "name": "Notes", "command": "foot nvim notes.md!"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "keys.change_shortcut", "value": value}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.tell(1.0);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.overlay.is_none());

    press(&mut rt, "list keys.shortcuts Super + Y › Remove");
    press(&mut rt, "dialog-accept");
    let sent = json!({"op": "actions.run", "key": "keys.remove_shortcut", "value": {"keys": "Super + Y"}});
    assert_eq!(asked(&mut rt), sent);

    press(&mut rt, "keys.add_shortcut button");
    for (name, text) in [("keys", "super w"), ("name", "Files"), ("command", "nautilus")] {
        press(&mut rt, &format!("dialog-{name}"));
        write(&mut rt, text);
    }
    press(&mut rt, "dialog-accept");
    let value = json!({"keys": "super w", "name": "Files", "command": "nautilus"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "keys.add_shortcut", "value": value}));
    rt.state.metrics.answer(1_000_003, Err("the keys Super + W are in use already: Close window".into()));
    rt.state.tell(1.0);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.fields["dialog-keys"].focused);
    let told = |text: &String| text.contains("in use already: Close window");
    assert!(texts(&rt).iter().any(told), "{:?}", texts(&rt));
}

/// A script is added by its event and then its file, and goes again with one press.
#[test]
fn a_hook_is_added_by_its_event() {
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    for chosen in [None, Some("/home/user/bin/20-lamp.sh")] {
        press(&mut rt, "hooks.add-trigger");
        press(&mut rt, "option-theme-set");
        assert!(rt.state.metrics.unsent.is_empty(), "nothing yet, without a file");
        let (_, options) = rt.file_dialog().expect("it asks for a file");
        assert!(options.title == "Add a script" && options.filters.is_empty());
        rt.resolve_file_dialog(chosen.map(Into::into)).unwrap();
        settle(&mut rt);
    }
    let value = json!({"event": "theme-set", "file": "/home/user/bin/20-lamp.sh"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "hooks.add", "value": value}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "take-back");
    let value = json!({"path": "theme-set.d/20-lamp.sh"});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "hooks.remove", "value": value}));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);

    // Why it wasn't added stands in the row.
    press(&mut rt, "hooks.add-trigger");
    press(&mut rt, "option-post-boot");
    rt.resolve_file_dialog(Some("/home/user/lamp.py".into())).unwrap();
    settle(&mut rt);
    asked(&mut rt);
    let why = "Omarchy runs scripts with Bash, and this one is for python3";
    rt.state.metrics.answer(1_000_003, Err(why.into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t.contains(why)), "{:?}", texts(&rt));
}

/// A script is removed from the menu of its row, whether it is on or not.
#[test]
fn a_hook_is_removed_from_its_menu() {
    let mut s = machine(Hub::Hooks);
    let row = |path: &str, on: bool| json!({"path": path, "name": "show", "event": "font-set", "on": on});
    let rows = vec![row("font-set.d/show.sample", false), row("theme-set", true)];
    s.metrics.put(Metric::HooksScripts, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    for (key, path) in [("font-set.d∕show", "font-set.d/show.sample"), ("theme-set", "theme-set")] {
        right_click(&mut rt, &format!("list hooks.scripts {key}"));
        let at = can(&rt).len() - 1;
        assert_eq!(can(&rt)[at], "Remove");
        press(&mut rt, &format!("offer-{at}"));
        assert!(rt.state.metrics.unsent.is_empty());
        press(&mut rt, "dialog-accept");
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "hooks.remove", "value": {"path": path}}));
    }
}

/// Only a widget that somebody added can be removed, and not without being asked.
#[test]
fn an_added_widget_is_removed_from_its_menu() {
    let mut s = machine(Hub::Bar);
    let row = |id: &str, own: bool| json!({"id": id, "name": id, "about": "", "replaces": "", "on": true, "section": "left", "at": 0, "own": own});
    let rows = json!({"state": "ok", "rows": [row("omarchy.clock", false), row("me.desks", true)]});
    s.metrics.put(Metric::BarWidgets, serde_json::from_value(rows).unwrap());
    let mut rt = app(s, (1040.0, 3000.0));
    right_click(&mut rt, "list bar.widgets omarchy.clock");
    assert!(!can(&rt).iter().any(|item| item == "Remove"), "{:?}", can(&rt));
    key(&mut rt, Key::Escape);
    right_click(&mut rt, "list bar.widgets me.desks");
    let last = can(&rt).len() - 1;
    assert_eq!(can(&rt)[last], "Remove");
    press(&mut rt, &format!("offer-{last}"));
    assert!(rt.state.metrics.unsent.is_empty());
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "bar.remove_plugin", "value": {"id": "me.desks"}}));
}

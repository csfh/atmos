//! Finding what there is on this machine.

use crate::{app, key, machine, press, reading, rect_of, settle, single, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::pages::Found;
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Search finds what has a name on this machine, and opens it where it is.
#[test]
fn search_finds_things_by_name() {
    let mut s = machine(Hub::Home);
    let row = |i: usize| json!({"name": format!("unit-{i:02}.service"), "title": format!("unit-{i:02}"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: (0..80).map(row).collect(), ..reading(State::Ok, []) });
    let device = |name: &str, i: usize| json!({"address": format!("00:0{i}"), "name": name, "kind": "headset", "connected": false, "battery": null});
    let rows = vec![device("Blue Sky", 1), device("Ann’s WH-1000XM4", 2)];
    s.metrics.put(Metric::BluetoothDevices, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 700.0));
    let search = |rt: &mut Runtime<AppState>, query: &str| {
        press(rt, "search");
        write(rt, query);
        rt.state.found().iter().filter_map(|f| Some((f.hub, f.thing.as_ref()?.name.clone()))).collect::<Vec<_>>()
    };
    // It is written as one likes, and is told with where it is.
    assert_eq!(search(&mut rt, "wh1000"), [(Hub::Bluetooth, "Ann’s WH-1000XM4".into())]);
    assert!(texts(&rt).contains(&"On this machine".into()), "{:?}", texts(&rt));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Bluetooth);
    assert_eq!(rt.state.arrival.sought.as_deref(), Some("list bluetooth.devices 00:02"));

    // One far down a long list is there too, and that list says why it is short.
    assert_eq!(search(&mut rt, "unit-77"), [(Hub::Services, "unit-77".into())]);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.typed("list services.user"), "unit-77");
    let [_, y, _, h] = rect_of(&rt, "/list services.user unit-77.service");
    assert!(y > 0.0 && y + h < 700.0, "it is in sight");

    // What has all the words comes before settings that have some.
    rt.state.clear_search();
    assert_eq!(atmos::pages::find("sky input").len().min(1), 1);
    assert!(search(&mut rt, "sky input").is_empty() && !rt.state.found().is_empty());
    rt.state.clear_search();
    let apps = vec![
        json!({"id": "a", "name": "Sky Input", "comment": "", "source": "", "icon": "", "at_login": false, "command": ""}),
    ];
    rt.state.metrics.put(Metric::AppsInstalled, Reading { rows: apps, ..reading(State::Ok, []) });
    assert_eq!(search(&mut rt, "sky input"), [(Hub::Applications, "Sky Input".into())]);
    assert_eq!(rt.state.found().len(), 1);
    // So does what is spelled like that: "latte" is no slip in "latest".
    rt.state.clear_search();
    assert!(!atmos::pages::find("latte").is_empty());
    assert_eq!(search(&mut rt, "latte"), [(Hub::Appearance, "Catppuccin Latte".into())]);
    assert_eq!(rt.state.found().len(), 1);

    // A coding agent is an app that opens, and is connected on a page of its own. A VPN has the name it was given.
    let agent = json!({"id": "agy", "name": "Antigravity", "icon": "", "connected": false, "can_connect": true});
    rt.state.metrics.put(Metric::AgentsInstalled, Reading { rows: vec![agent], ..reading(State::Ok, []) });
    let app = json!({"id": "agy", "name": "Antigravity", "comment": "", "source": "", "icon": "", "at_login": false, "command": ""});
    rt.state.metrics.put(Metric::AppsInstalled, Reading { rows: vec![app], ..reading(State::Ok, []) });
    let vpn = json!({"id": "0a", "name": "Harbour Office", "kind": "VPN", "on": false});
    rt.state.metrics.put(Metric::NetworkVpns, Reading { rows: vec![vpn], ..reading(State::Ok, []) });
    rt.state.clear_search();
    let both = [(Hub::Applications, "Antigravity".into()), (Hub::Agentic, "Antigravity".into())];
    assert_eq!(search(&mut rt, "antigrav"), both);
    rt.state.clear_search();
    assert_eq!(search(&mut rt, "harbour"), [(Hub::Network, "Harbour Office".into())]);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.arrival.sought.as_deref(), Some("list network.vpns 0a"));

    // One letter would find too many, and a page still comes first.
    rt.state.clear_search();
    assert!(search(&mut rt, "u").is_empty());
    rt.state.clear_search();
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(search(&mut rt, "blue"), [(Hub::Bluetooth, "Blue Sky".into())]);
    assert_eq!(rt.state.found()[0], atmos::pages::Found::page(Hub::Bluetooth));
}

/// The lists that search goes through are only read while somebody searches.
#[test]
fn a_search_reads_what_it_needs() {
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    let reads = |rt: &Runtime<AppState>| rt.state.followed_metrics().contains(&Metric::ServicesSystem);
    assert!(!reads(&rt));
    press(&mut rt, "search");
    assert!(reads(&rt), "from the moment it has the focus");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!reads(&rt));
}

/// Search finds a theme by its name, also one that the page doesn't show at first, and doesn't put
/// it on by itself.
#[test]
fn search_finds_a_theme() {
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "search");
    // From here on they are read.
    let row = |i: usize| json!({"slug": format!("theme-{i}"), "name": format!("Number{i} Night"), "dark": true, "own": false, "background": "#1a1b26", "foreground": "#a9b1d6", "accent": null});
    let themes = Reading { rows: (0..30).map(row).collect(), ..reading(State::Ok, []) };
    rt.state.metrics.put(Metric::AppearanceThemes, themes);
    write(&mut rt, "number27");
    let row = rt.state.found()[0].row();
    assert!(rect_of(&rt, &format!("/{row}/icon/accent"))[2] > 0.0, "it shows its colors");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Appearance);
    rt.state.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("theme-0".into())));
    rt.invalidate();
    settle(&mut rt);
    let [_, y, _, h] = rect_of(&rt, "/theme-theme-27");
    assert!(y > 0.0 && y + h < 700.0, "its card is in sight: {y}, {h}");
    assert!(rt.state.metrics.attempt(Metric::AppearanceTheme).is_none());
}

/// Somebody also types what to do with a thing, or what kind of thing it is. That leads to the thing, unless a
/// setting is called so.
#[test]
fn things_are_found_with_what_to_do_with_them() {
    let mut s = machine(Hub::Home);
    let mut found = |query: &str| {
        s.search.query = query.into();
        let all = s.found().into_iter();
        all.map(|f| f.thing.map_or(f.label.to_string(), |thing| format!("*{}", thing.name))).collect::<Vec<_>>()
    };
    for (query, first) in [
        ("uninstall firefox", "*Firefox"),
        ("remove firefox", "*Firefox"),
        ("firefox app", "*Firefox"),
        ("switch to tokyo night", "*Tokyo Night"),
        ("tokyo night theme", "*Tokyo Night"),
        ("connect cafe", "*Cafe"),
        ("forget home attic", "*Home: attic"),
        ("remove night profile", "*Night"),
        ("forget headset", "*Headset"),
        ("disconnect headset", "*Headset"),
        ("firefox volume", "*Firefox"),
        ("mute mpv", "*mpv"),
        ("volume of mpv", "*mpv"),
        ("firefox's volume", "*Firefox"),
        // These are called so themselves.
        ("use night light", "Night light"),
        ("remove app", "Installed apps"),
        ("change theme", "Theme"),
        ("change keyboard", "Keyboard layout"),
        ("set volume", "Volume"),
        ("restart sound", "Restart audio"),
        ("delete a profile", "Saved profiles"),
    ] {
        assert_eq!(found(query)[0], first, "{query}: {:?}", found(query));
    }
    // What plays is found by its name, after the app, and where its volume is asked for.
    let places = |query: &str| {
        let mut s = machine(Hub::Home);
        s.search.query = query.into();
        s.found().iter().map(|f| f.hub).collect::<Vec<_>>()
    };
    assert_eq!(places("firefox"), [Hub::Applications, Hub::Sound]);
    assert_eq!(places("firefox volume"), [Hub::Sound]);
    assert_eq!(places("remove firefox"), [Hub::Applications]);
    // There are hundreds of services and shortcuts, with common words in their names.
    assert!(found("open terminal").iter().all(|name| !name.starts_with('*')), "{:?}", found("open terminal"));
}

/// A slip of the finger still finds what has a name of its own, in the sidebar and in a long list. What fits
/// as it was typed comes alone.
#[test]
fn a_typo_finds_names_too() {
    let mut s = machine(Hub::Software);
    let found = |s: &mut AppState, query: &str| {
        s.search.query = query.into();
        let all = s.found().into_iter();
        all.map(|f| f.thing.map_or(f.label.to_string(), |thing| format!("*{}", thing.name))).collect::<Vec<_>>()
    };
    // It is an app, and plays something.
    for query in ["firefox", "firefx", "fierfox"] {
        assert_eq!(found(&mut s, query), ["*Firefox", "*Firefox"], "{query}");
    }
    assert_eq!(found(&mut s, "catpuccin"), ["*Catppuccin Latte"]);
    assert_eq!(found(&mut s, "firefox browser"), ["Browser", "*Firefox", "*Firefox"]);
    assert_eq!(found(&mut s, "fonts")[0], "Font");
    // Two slips are another word, and what is found needs no guess.
    assert!(found(&mut s, "fxrefax").is_empty());
    assert!(found(&mut s, "volume").iter().all(|name| !name.starts_with('*')));
    s.search.query.clear();

    let names = [
        "firefox",
        "firewalld",
        "gimp",
        "htop",
        "inkscape",
        "jq",
        "krita",
        "less",
        "mpv",
        "nano",
        "openssh-askpass",
        "perl",
    ];
    let row = |name: &&str| json!({"name": name, "version": "1", "about": "", "size": 1.0, "source": ""});
    let rows: Vec<_> = names.iter().map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1600.0));
    for (query, want) in [
        ("fire", vec!["firefox", "firewalld"]),
        ("inkscpae", vec!["inkscape"]),
        ("opnessh-ask", vec!["openssh-askpass"]),
        ("++", vec![]),
        ("zzzzzz", vec![]),
    ] {
        *rt.state.field("list software.packages") = rune::TextEdit::new(query);
        rt.invalidate();
        settle(&mut rt);
        let all = texts(&rt);
        let shown: Vec<_> = names.iter().filter(|name| all.iter().any(|t| t == *name)).copied().collect();
        assert_eq!(shown, want, "{query}");
    }
}

/// What is called what is asked for comes before settings that only tell of it, and after those that are
/// called so themselves. The arrows go through the results as they are listed.
#[test]
fn a_name_comes_before_a_description() {
    let row = |id: &str, does: &str| json!({"id": id, "keys": id, "does": does, "also": []});
    let rows = vec![row("Super + W", "Close window"), row("Super + L", "Lock system"), row("Super + V", "Volume up")];
    let mut s = machine(Hub::Home);
    s.metrics.put(Metric::KeysShortcuts, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    for (query, first) in
        [("close", true), ("close window", true), ("lock", false), ("volume", false), ("sound volume", false)]
    {
        press(&mut rt, "search");
        write(&mut rt, query);
        let found = rt.state.found();
        assert_eq!(found[0].is_shortcut(), first, "{query}: {}", found[0].name());
        // They are below each other in this order.
        let tops: Vec<_> = found.iter().map(|f| rect_of(&rt, &format!("/{}", f.row()))[1]).collect();
        assert!(tops.is_sorted(), "{query}: {tops:?}");
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

/// Services come after what is looked for more often, and don't take its room.
#[test]
fn services_come_last() {
    let mut s = machine(Hub::Home);
    let service = |i: usize| json!({"name": format!("volume-monitor-{i}.service"), "title": format!("volume-monitor-{i}"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: (0..12).map(service).collect(), ..reading(State::Ok, []) });
    let keys = vec![json!({"id": "Super + U", "keys": "Super + U", "does": "Turn the volume up", "also": []})];
    s.metrics.put(Metric::KeysShortcuts, Reading { rows: keys, ..reading(State::Ok, []) });
    let app_row = json!({"id": "a", "name": "Loud Volume", "comment": "", "source": "", "icon": "", "at_login": false, "command": ""});
    s.metrics.put(Metric::AppsInstalled, Reading { rows: vec![app_row], ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1200.0));
    for (query, first) in [("volume", "Volume"), ("volume monitor", "volume-monitor-0")] {
        press(&mut rt, "search");
        write(&mut rt, query);
        let found = rt.state.found();
        assert_eq!(found[0].name(), first, "{query}");
        assert_eq!(found.iter().filter(|f| f.is_service() && !f.is_all()).count(), 4, "{query}");
        // They are below each other in this order.
        let tops: Vec<_> = found.iter().map(|f| rect_of(&rt, &format!("/{}", f.row()))[1]).collect();
        assert!(tops.is_sorted(), "{query}: {tops:?}");
        if query == "volume" {
            let names: Vec<_> = found.iter().filter(|f| f.thing.is_some()).map(atmos::pages::Found::name).collect();
            assert_eq!(names[..3], ["Loud Volume", "Turn the volume up", "volume-monitor-0"]);
        }
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

/// The shortcuts of the window itself stand below those of the desktop, so their key leads down to them, also
/// while the others have yet to be read. Search finds them by what they do and by their keys.
#[test]
fn the_shortcuts_of_the_window_are_found() {
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    rt.key(KeyEvent { key: Key::Command('/'), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
    settle(&mut rt);
    let row = |i: usize| json!({"id": format!("k{i}"), "keys": format!("Super + F{i}"), "does": format!("Thing {i}"), "also": []});
    let table = Reading { rows: (1..12).map(row).collect(), ..reading(State::Ok, []) };
    rt.state.metrics.put(Metric::KeysShortcuts, table);
    rt.invalidate();
    settle(&mut rt);
    let heading = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Atmos shortcuts")).unwrap().rect;
    assert!(heading[1] > 0.0 && heading[1] < 600.0, "{heading:?}");

    for (asked, name) in [("ctrl+z", "Undo the last change"), ("next page", "Next page")] {
        rt.state.search.query = asked.into();
        let found = rt.state.found().into_iter().find(|f| f.name() == name).unwrap_or_else(|| panic!("{asked}"));
        assert!(found.is_shortcut());
        rt.state.go(&found);
        rt.invalidate();
        settle(&mut rt);
        let row = rt.elements().into_iter().find(|e| e.text.as_deref() == Some(name)).unwrap().rect;
        assert!(row[1] > 40.0 && row[1] + row[3] < 700.0, "{asked}: {row:?}");
    }

    // The search on the page looks through both.
    let mut rt = app(rt.state, (1040.0, 1600.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    press(&mut rt, "list keys.shortcuts");
    write(&mut rt, "undo");
    settle(&mut rt);
    assert!(says(&rt, "Undo the last change") && !says(&rt, "Next page") && says(&rt, "1 of 28"));
    assert!(!texts(&rt).iter().any(|t| t.starts_with("No match")), "{:?}", texts(&rt));
    press(&mut rt, "clear");
    write(&mut rt, "thing 3");
    settle(&mut rt);
    assert!(says(&rt, "Thing 3") && !says(&rt, "Atmos shortcuts"));
    // Its key leads to them also while something else is searched for.
    let found = Found::own_shortcuts();
    rt.state.go(&found);
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "Atmos shortcuts") && says(&rt, "Undo the last change"));

    // The way to the rest counts both lists, as the search it leads to does.
    rt.state.search.query = "the".into();
    let found = rt.state.found();
    let all = found.iter().find(|f| f.is_shortcut() && f.name().starts_with("Show all")).expect("no way to the rest");
    assert_eq!(all.key.as_deref(), Some("list keys.shortcuts"));
    let (name, all) = (all.name().to_string(), all.clone());
    rt.state.go(&all);
    rt.invalidate();
    settle(&mut rt);
    let count = name.trim_start_matches("Show all ");
    assert!(texts(&rt).iter().any(|t| *t == format!("{count} of 28")), "{name}: {:?}", texts(&rt));
}

/// Who types keys is led to what they do, and to nothing that is only called alike: "Ctrl + Home" isn't about
/// the page Home. Keys that nothing has are free, for which there is no package.
#[test]
fn keys_lead_to_what_has_them_alone() {
    let row = |does: &str, keys: &str| json!({"id": keys, "does": does, "keys": keys, "also": []});
    let rows = vec![row("Layout", "Super + L"), row("Keep Alt + Space", "Super + K")];
    let found = |query: &str, read: bool| {
        let mut s = machine(Hub::Windows);
        let state = if read { State::Ok } else { State::Pending };
        s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.clone(), ..reading(state, []) });
        s.search.query = query.into();
        let names: Vec<_> = s.found().iter().map(|found| found.name().to_string()).collect();
        let rt = app(s, (1040.0, 900.0));
        (names, texts(&rt), rt.find("search-packages").is_some())
    };
    assert_eq!(found("win l", true).0, ["Layout"]);
    for (query, keys) in
        [("ctrl home", "Ctrl + Home"), ("alt space", "Alt + Space"), ("shift+super+f7", "Super + Shift + F7")]
    {
        let (names, said, packages) = found(query, true);
        assert!(names.is_empty() && !packages, "{query}: {names:?}");
        assert!(said.contains(&format!("No desktop shortcut uses {keys}.")), "{query}: {said:?}");
        // Nobody knows before they were read.
        assert!(!found(query, false).1.iter().any(|t| t.starts_with("No desktop shortcut")), "{query}");
    }
    assert!(!found("control sound", true).0.is_empty(), "these are words");
}

/// An app that has the word in its name comes before what is only also called so, but not before what has it in
/// its own name. The rows are below each other in the order that the arrow keys go through.
#[test]
fn an_app_of_that_name_comes_before_a_guess() {
    let mut s = machine(Hub::Home);
    let row = |name: &str| json!({"id": name, "name": name, "comment": "", "source": "", "icon": "", "at_login": false, "command": ""});
    let rows = ["Game Vibes", "Docker", "Gamepad Tester"].map(row).to_vec();
    s.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    let service = json!({"name": "game-mode.service", "title": "game-mode", "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: vec![service], ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    for (query, first, last) in [
        ("game", "Game Vibes", "game-mode"),
        ("docker", "Docker without a password", "Docker"),
        ("wallpaper", "Wallpaper", "Appearance"),
    ] {
        press(&mut rt, "search");
        write(&mut rt, query);
        settle(&mut rt);
        let found = rt.state.found();
        let names: Vec<_> = found.iter().map(|f| f.name().to_string()).collect();
        assert_eq!((&*names[0], &**names.last().unwrap()), (first, last), "{query}: {names:?}");
        let tops: Vec<_> = found.iter().map(|f| rect_of(&rt, &format!("/{}", f.row()))[1]).collect();
        assert!(tops.is_sorted(), "{query}: {names:?} {tops:?}");
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

//! Single pages: the parts of the machine, its programs, and who may use it.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{
    BLUE, RED, announced, app, asked, key, machine, plain, press, reading, rect_of, settle, single, spoken, texts,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};

/// Where it says that a restart is needed it can be done, but not by a slip of the hand.
#[test]
fn a_needed_restart_is_one_press_and_an_answer_away() {
    let mut s = machine(Hub::System);
    let mut rt = app(s, (1040.0, 2000.0));
    let has = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/power.restart button"));
    assert!(has(&rt));
    press(&mut rt, "power.restart button");
    settle(&mut rt);
    match &rt.state.overlay {
        Some(Overlay::Dialog(dialog)) => {
            assert_eq!((dialog.title.as_str(), dialog.button.as_str()), ("Restart the machine?", "Restart"));
            assert!(dialog.danger && dialog.body.contains("saved"), "{}", dialog.body);
        }
        other => panic!("{other:?}"),
    }
    assert!(rt.state.metrics.work("power.restart").is_none(), "it asks first");

    s = machine(Hub::System);
    s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text("No".into())));
    assert!(!has(&app(s, (1040.0, 2000.0))));
}

/// A script of Omarchy is told by when it runs, in words.
#[test]
fn a_hook_says_when_it_runs() {
    let hook = |name: &str, event: &str| json!({"path": format!("{event}.d/{name}"), "name": name, "event": event, "on": true});
    let rows = [hook("setup-agent.hook", "post-update"), hook("10-sync.sh", "theme-set"), hook("show", "my-app-start")];
    let mut s = machine(Hub::Hooks);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::HooksScripts, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 1200.0)));
    for said in [
        "Setup agent",
        "After an Omarchy update",
        "Sync",
        "When the theme changes",
        "Show",
        "When another program runs “my-app-start”",
    ] {
        assert!(all.iter().any(|t| t == said), "{said}: {all:?}");
    }
}

/// An agent that Atmos can't connect has no switch, and says what to do instead.
#[test]
fn an_agent_without_a_switch_says_what_to_do() {
    let mut rt = app(machine(Hub::Agentic), (560.0, 1200.0));
    rt.poll = Some(atmos::live::poll);
    let all = rt.elements();
    let switches: Vec<_> = all.iter().filter(|e| e.path.ends_with(" switch")).map(|e| e.path.as_str()).collect();
    assert!(switches.iter().any(|path| path.contains("pi")), "{switches:?}");
    assert!(!switches.iter().any(|path| path.contains("opencode")), "{switches:?}");
    let says = "Add atmos mcp to its MCP servers yourself.";
    assert!(texts(&rt).iter().any(|t| t == says), "{:?}", texts(&rt));
    // The command is in a box, as in the note below, and is read out as it was written.
    let line = rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| plain(t) == says)).unwrap();
    assert_ne!(line.text.as_deref(), Some(says), "it has no room for a box");
    assert!(rt.accessibility_json().to_string().contains(says));
    // The command is a press away, with a space that a terminal knows.
    let copy = "list agents.installed opencode button 0";
    let place = rect_of(&rt, &format!("/{copy}"));
    let (x, y) = rt.find(copy).unwrap();
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    (0..10).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let taken = rt.copy_request.take().map(|copy| copy.content().text().to_string());
    assert_eq!(taken.as_deref(), Some("atmos mcp"));
    assert!(texts(&rt).contains(&"Copied".into()) && rt.state.metrics.unsent.is_empty());
    for _ in 0..180 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rect_of(&rt, &format!("/{copy}")), place);
}

/// Of what a machine with containers has, only what says something is listed, with its own first.
#[test]
fn connections_are_the_ones_that_matter() {
    let row = |name: &str, kind: &str, state: &str, address: &str| json!({"name": name, "kind": kind, "state": state, "connection": name, "address": address, "hardware": "00"});
    let mut named = row("br-9ad9e8b7f2eb", "Bridge", "connected", "172.25.0.1/16");
    named["network"] = json!("shop_default");
    let rows = [
        row("br-18b85740fde2", "Bridge", "connected", "172.18.0.1/16"),
        named,
        row("enp1s0", "Ethernet", "connected", "192.0.2.7/24"),
        row("eth0", "Ethernet", "unavailable", ""),
        row("veth93ef7c4", "Ethernet", "unmanaged", ""),
        row("wlan0", "Wi-Fi", "unavailable", ""),
    ];
    let mut s = machine(Hub::Network);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::NetworkInterfaces, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 4000.0)));
    let at = |said: &str| all.iter().position(|t| t == said).unwrap_or_else(|| panic!("{said}: {all:?}"));
    assert!(at("Ethernet · enp1s0") < at("Docker network · br-18b85740fde2"));
    assert_eq!(at("Docker network · shop_default") + 1, at("br-9ad9e8b7f2eb · 00"));
    let _ = (at("No cable"), at("Off"));
    assert!(!all.iter().any(|t| t.contains("veth") || t.contains("Unmanaged")), "{all:?}");
}

/// Keys have the names that people know, and are found by them.
#[test]
fn keys_have_the_names_on_them() {
    let rows = [
        json!({"id": "a", "keys": "Alt + AudioRaiseVolume", "does": "Louder", "also": ""}),
        json!({"id": "b", "keys": "Alt_R", "does": "Dictate", "also": ""}),
    ];
    let mut s = machine(Hub::Keybindings);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::KeysShortcuts, serde_json::from_value(table).unwrap());
    let items = atmos::pages::of(Hub::Keybindings).iter().flat_map(|section| section.items);
    let found: Vec<_> = items.filter_map(|item| item.reorders()).map(|list| list.entries(&s)).collect();
    let by = |query: &str| found.iter().flat_map(|list| list.iter()).filter(|entry| entry.matches(query)).count();
    assert_eq!((by("volume up"), by("right alt")), (1, 1));
    let all = texts(&app(s, (1040.0, 2000.0)));
    assert!(["Volume up", "Right Alt"].iter().all(|key| all.iter().any(|t| t == key)), "{all:?}");
}

/// The keys that show what they do are not what anybody looks for, and come after all others.
#[test]
fn shortcuts_start_with_what_is_not_on_the_keys() {
    let row = |keys: &str, does: &str| json!({"id": keys, "keys": keys, "does": does, "also": ""});
    let rows = [
        row("AudioRaiseVolume", "Louder"),
        row("Alt + TouchpadToggle", "Touchpad"),
        row("Super + W", "Close window"),
        row("Super + Left button", "Move window"),
        row("Display", "Next layout"),
        row("Super + Ctrl + Alt + Alt_R", "Dictate"),
        row("Super + Left", "Focus left"),
    ];
    let mut s = machine(Hub::Keybindings);
    s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
    let list = atmos::pages::list_of(Hub::Keybindings, "list keys.shortcuts").unwrap().entries(&s);
    let told: Vec<_> = list.iter().map(|e| e.keys.join("/")).collect();
    let want = [
        "Super + W",
        "Super + Left button",
        "Super + Ctrl + Right Alt",
        "Super + Left",
        "Volume up",
        "Alt + Touchpad",
        "Display",
    ];
    assert_eq!(told, want);
}

/// Three rows for each of ten workspaces would be most of what there is to look through. Whoever searches for one of
/// them finds that one, by its number or its keys.
#[test]
fn shortcuts_with_the_keys_of_numbers_are_one_row() {
    let row = |keys: String, does: String| json!({"id": keys, "keys": keys, "does": does, "also": ""});
    let mut rows = vec![row("Super + W".into(), "Close window".into())];
    for n in 1..=10 {
        rows.push(row(format!("Super + {}", n % 10), format!("Switch to workspace {n}")));
        rows.push(row(format!("Super + Shift + {}", n % 10), format!("Move window to workspace {n}")));
    }
    // Neither two of a kind, nor other keys than those with the numbers.
    rows.extend((1..=2).map(|n| row(format!("Alt + {n}"), format!("Open panel {n}"))));
    rows.extend((1..=3).map(|n| row(format!("Super + F{n}"), format!("Desk {n}"))));
    let mut s = machine(Hub::Keybindings);
    s.metrics.put(Metric::KeysShortcuts, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1400.0));
    let named = |rt: &Runtime<AppState>| {
        let all = texts(rt).iter().map(|text| plain(text)).collect::<Vec<_>>();
        let from = all.iter().position(|text| text == "Close window").unwrap_or_default();
        let to = all.iter().position(|text| text == "Atmos shortcuts").unwrap_or(all.len());
        all[from..to].iter().filter(|text| text.contains(' ')).cloned().collect::<Vec<_>>()
    };
    let told = [
        "Close window",
        "Switch to workspace 1–10",
        "Move window to workspace 1–10",
        "Open panel 1",
        "Open panel 2",
        "Desk 1",
        "Desk 2",
        "Desk 3",
    ];
    assert_eq!(named(&rt), told);
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Super + Shift + 1–0"));
    for query in ["workspace 7", "super+7"] {
        *rt.state.field("list keys.shortcuts") = rune::TextEdit::new(query);
        rt.invalidate();
        settle(&mut rt);
        let all = texts(&rt).iter().map(|text| plain(text)).collect::<Vec<_>>();
        assert!(all.iter().any(|text| text == "Switch to workspace 7"), "{query}: {all:?}");
        assert!(!all.iter().any(|text| text.contains("1–10")), "{query}: {all:?}");
    }
}

/// Two hundred rows are easier to look through with headings. A search has none, and neither has a list that is all
/// about the same.
#[test]
fn shortcuts_have_a_heading_for_each_group() {
    let row = |keys: &str, does: &str, group: Option<&str>| json!({"id": keys, "keys": keys, "does": does, "also": "", "group": group});
    let mut rows = vec![
        row("AudioMute", "Mute", Some("media")),
        row("Super + D", "Desks", None),
        row("Super + Z", "New one of Omarchy", Some("unheard of")),
        row("Super + Enter", "Terminal", Some("apps")),
        row("Super + W", "Close window", Some("windows")),
        json!({"id": "Super + Y", "keys": "Super + Y", "does": "Notes", "also": "", "command": "foot"}),
    ];
    rows.extend((1..=6).map(|n| row(&format!("Super + {n}"), &format!("Switch to workspace {n}"), Some("workspaces"))));
    let shown = |rows: &[serde_json::Value], query: &str| {
        let mut s = machine(Hub::Keybindings);
        s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
        *s.field("list keys.shortcuts") = rune::TextEdit::new(query);
        let rt = app(s, (1040.0, 1600.0));
        let of_list = |e: &rune::ElementInfo| e.path.contains("list keys.shortcuts ") && e.role == "heading";
        let titles = rt.elements().into_iter().filter(of_list).filter_map(|e| e.text).collect::<Vec<_>>();
        (titles, texts(&rt).iter().map(|text| plain(text)).collect::<Vec<_>>())
    };
    let (titles, all) = shown(&rows, "");
    let want = ["Added shortcuts", "Windows", "Workspaces", "Apps", "Other shortcuts", "Special keys"];
    assert_eq!(titles, want);
    // The sidebar comes before it, and has some of these words too.
    let at = |what: &str| all.iter().rposition(|text| text == what).unwrap_or_else(|| panic!("{what}: {all:?}"));
    let order =
        ["Notes", want[1], "Close window", want[2], "Switch to workspace 1–6", want[3], "Terminal", want[4], "Desks"];
    assert!(order.map(at).is_sorted(), "{all:?}");
    assert!([want[4], "New one of Omarchy", want[5]].map(at).is_sorted(), "{all:?}");
    assert!(shown(&rows, "workspace").0.is_empty());
    assert!(shown(&rows[6..], "").0.is_empty(), "there is nothing to tell apart");
}

/// Keys that do two things at once are there once, under what only they do, and say the other. Either finds them.
#[test]
fn keys_that_do_two_things_are_told_once() {
    let row = |id: &str, keys: &str, does: &str, also: &str| json!({"id": id, "keys": keys, "does": does, "also": also, "group": "windows"});
    let mut rows = vec![
        row("a", "Alt + Shift + Tab", "Raise it", "Previous window"),
        row("b", "Alt + Tab", "Next window", "Raise it"),
        row("c", "Alt + Shift + Tab", "Previous window", "Raise it"),
        row("d", "Alt + Tab", "Raise it", "Next window"),
        row("e", "Alt + Space", "Dictate", "Keep menus closed"),
        json!({"id": "f", "keys": "Alt + Space", "does": "Keep menus closed", "also": "Dictate"}),
        row("g", "Super + D", "Dictate", ""),
    ];
    let told = |rows: &[serde_json::Value]| {
        let mut s = machine(Hub::Keybindings);
        s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
        let list = atmos::pages::list_of(Hub::Keybindings, "list keys.shortcuts").unwrap().entries(&s);
        assert_eq!(list.iter().filter(|e| e.matches("raise it")).count(), 2);
        list.iter().map(|e| format!("{}: {} ({})", e.keys[0], e.title, e.detail)).collect::<Vec<_>>()
    };
    let want = [
        "Alt + Tab: Next window (Also: Raise it)",
        "Alt + Shift + Tab: Previous window (Also: Raise it)",
        "Alt + Space: Dictate (Also: Keep menus closed)",
        "Super + D: Dictate ()",
    ];
    assert_eq!(told(&rows), want);
    // One's own stays, for it can be changed.
    rows[5]["command"] = json!("true");
    assert!(told(&rows)[0].starts_with("Alt + Space: Keep menus closed"), "{:?}", told(&rows));
}

/// Two shortcuts for the same are told in one row, and found by either. What does more than its name says stays
/// by itself.
#[test]
fn two_shortcuts_for_the_same_share_a_row() {
    let row = |keys: &str, does: &str, also: &str| json!({"id": keys, "keys": keys, "does": does, "also": also});
    let rows = [
        row("Super + W", "Close window", ""),
        row("Alt + Tab", "Next window", "Raise it"),
        row("Super + Q", "Close window", ""),
        row("Super + N", "Next window", ""),
        row("Super + F4", "Close window", ""),
    ];
    let mut s = machine(Hub::Keybindings);
    s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
    let list = atmos::pages::list_of(Hub::Keybindings, "list keys.shortcuts").unwrap().entries(&s);
    let told: Vec<_> = list.iter().map(|e| format!("{}: {}", e.title, e.keys.join(" or "))).collect();
    let want = [
        "Close window: Super + W or Super + Q",
        "Next window: Alt + Tab",
        "Next window: Super + N",
        "Close window: Super + F4",
    ];
    assert_eq!(told, want);
    assert!(list[0].matches("super q") && list[0].matches("super w"));

    // Not where they would leave too little room for the name in a narrow window.
    let does = ["Keyboard brightness down", "Keyboard brightness up", "Theme menu"];
    let rows = [
        row("KbdBrightnessDown", does[0], ""),
        row("Ctrl + MonBrightnessDown", does[0], ""),
        row("KbdBrightnessUp", does[1], ""),
        row("Ctrl + MonBrightnessUp", does[1], ""),
        row("Super + Ctrl + Shift + Space", does[2], ""),
        row("Super + Ctrl + T", does[2], ""),
    ];
    s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
    let list = atmos::pages::list_of(Hub::Keybindings, "list keys.shortcuts").unwrap().entries(&s);
    assert_eq!(list.iter().filter(|e| e.title == does[0]).count(), 2);
    assert_eq!(list.iter().filter(|e| e.title == does[2]).count(), 1);
    let rt = app(s, (560.0, 3000.0));
    for name in does {
        let all = rt.elements();
        let e = all.iter().find(|e| e.text.as_deref() == Some(name) && e.path.contains("keys.shortcuts")).unwrap();
        let needs = rune::text::advance(name, atmos::theme::type_::STRONG);
        assert!(e.rect[2] + 1.0 >= needs, "{name} has {} of {needs}", e.rect[2]);
    }
}

/// The picture of the account is shown and not named, also a new one under the old name. One that
/// can't be shown has its name at least.
#[test]
fn the_account_shows_its_picture() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("face");
    let page = |rt: &mut Runtime<AppState>| {
        // Decoding is done by threads of its own. Only that it is done draws the page again.
        rt.invalidate();
        for _ in 0..200 {
            settle(rt);
            let ends = |end: &str| rt.elements().iter().any(|e| e.path.ends_with(end));
            assert!(ends("/accounts.picture/control/picture"), "there is always something round");
            let unseen = texts(rt).iter().any(|t| plain(t) == "No preview for this picture.");
            if unseen || !ends("/picture/nobody") {
                return (!ends("/picture/nobody"), unseen);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the picture is never ready");
    };
    let mut s = machine(Hub::Accounts);
    s.metrics.put(Metric::AccountsPicture, single(State::Ok, Value::Text(file.display().to_string())));
    let mut rt = app(s, (560.0, 1000.0));
    rt.poll = Some(atmos::live::poll);
    assert_eq!(page(&mut rt), (false, true), "there is no such file");
    let id = |rt: &Runtime<AppState>| rt.state.pictures.borrow_mut().of(&file).unwrap().id();

    std::fs::write(&file, RED).unwrap();
    assert_eq!(page(&mut rt), (true, false));
    let (red, row) = (id(&rt), rect_of(&rt, "/accounts.picture"));
    assert_eq!(row[3], 56.0, "it makes the row higher");
    std::fs::write(&file, [BLUE, b"more"].concat()).unwrap();
    assert_eq!(page(&mut rt), (true, false));
    assert_ne!(id(&rt), red, "it is still the old one");

    let webp = b"RIFF<\x00\x00\x00WEBPVP8 0\x00\x00\x00\xd0\x01\x00\x9d\x01*\x08\x00\x08\x00\x01@&%\xa0\x02t\xba\x01\xf8\x00\x03\xb0\x00\xfe\xf2\xeb\x7f\xfc\xd8\x15\xcds\xef\xf7\xff\xd2\xe0\xfd.\x0f\xd2\xe0\xff\xd2\x90\x00\x00";
    std::fs::write(&file, webp).unwrap();
    assert_eq!(page(&mut rt), (true, false), "Choose offers those, too");

    std::fs::write(&file, "RIFF, as a WebP has it").unwrap();
    assert_eq!(page(&mut rt), (false, true));
    std::fs::remove_dir_all(&folder).unwrap();

    // Nor does the row move when there is none at all.
    rt.state.metrics.put(Metric::AccountsPicture, reading(State::Unavailable, []));
    rt.invalidate();
    settle(&mut rt);
    let all = rt.elements();
    assert!(all.iter().any(|e| e.path.ends_with("/accounts.picture/control/picture/nobody")));
    assert_eq!(rect_of(&rt, "/accounts.picture"), row);
}

/// Apps have their icons in front, and the names of those without one are in line with the rest,
/// also while the list is being read.
#[test]
fn apps_have_their_icons() {
    for window in [(1040.0, 1400.0), (480.0, 1400.0)] {
        let rt = app(machine(Hub::Applications), window);
        let all = rt.elements();
        let of = |start: &str, end: &str| {
            // The button for the menu of a row has one, too.
            let of = all.iter().filter(|e| e.path.contains(start) && e.path.ends_with(end));
            of.filter(|e| !e.path.contains("/control/")).map(|e| e.rect).collect::<Vec<_>>()
        };
        for (list, count) in [("/list apps.installed ", 5), ("/list apps.startup ", 3)] {
            let (icons, labels) = (of(list, "/icon"), of(list, "/labels"));
            assert_eq!((icons.len(), labels.len()), (count, count), "{list}");
            for (icon, label) in icons.iter().zip(&labels) {
                assert_eq!((icon[2], icon[3], label[0] - icon[0]), (28.0, 28.0, 40.0), "{list}");
            }
        }
        // Pages without apps have none.
        let services = app(machine(Hub::Services), window).elements();
        assert!(!services.iter().any(|e| e.path.contains("/list ") && e.path.ends_with("/icon")));

        let mut s = machine(Hub::Applications);
        s.metrics.put(Metric::AppsInstalled, reading(State::Pending, []));
        let rt = app(s, window);
        let blank = rect_of(&rt, "/list apps.installed reading 0/labels");
        assert_eq!(blank[0], of("/list apps.installed ", "/labels")[0][0]);
    }
}

/// The waves of a network that aren't lit are still there, in the same place.
#[test]
fn networks_show_how_strong_they_are() {
    let rt = app(machine(Hub::Network), (1040.0, 2000.0));
    let all = rt.elements();
    let of = |end: &str| {
        let of = all.iter().filter(|e| e.path.contains("/list network.wifi_networks ") && e.path.ends_with(end));
        of.map(|e| e.rect).collect::<Vec<_>>()
    };
    assert_eq!(of("/icon/glyph").len(), 3);
    assert_eq!(of("/icon/glyph"), of("/icon/unlit"));
}

/// What ends or pauses the work on the machine says first what becomes of the open programs.
#[test]
fn the_power_buttons_say_what_becomes_of_programs() {
    let rt = app(machine(Hub::Power), (1040.0, 1200.0));
    let all = spoken(&rt);
    for (name, closes) in
        [("Lock", false), ("Suspend", false), ("Log out", true), ("Restart", true), ("Shut down", true)]
    {
        let (node, _) = all.iter().find(|(n, _)| n["role"] == "button" && n["name"] == name).unwrap();
        let hint = node["description"].as_str().unwrap_or_default();
        assert!(hint.contains("our programs") && hint.contains("Closes") == closes, "{name}: {hint}");
        assert!(texts(&rt).iter().any(|t| t == hint), "{hint}");
    }
}

/// A drive has the icon of its kind. What is kept on it hasn't: how much is free needs the room.
#[test]
fn drives_have_the_icon_of_their_kind() {
    let icons =
        [("NVMe SSD", "solid-state"), ("SSD", "solid-state"), ("Hard disk", "hard-drive-2-line"), ("USB", "usb-stick")];
    for (kind, want) in icons {
        assert_eq!(atmos::ui::icons::device(kind).unwrap().name, want);
    }
    let rt = app(machine(Hub::Disks), (560.0, 900.0));
    let of = |list: &str| {
        let all = rt.elements();
        all.iter().filter(|e| e.path.contains(&format!("list {list} ")) && e.path.ends_with("/icon/glyph")).count()
    };
    assert_eq!((of("disks.drives"), of("disks.mounted")), (3, 0));
}

/// Keys that do several things at once say so in the one row that they have.
#[test]
fn shared_shortcuts_say_what_else_they_do() {
    let mut s = machine(Hub::Keybindings);
    let row = |id: &str, does: &str, also: &str| json!({"id": id, "keys": "Alt + Tab", "does": does, "also": also});
    let rows = [
        row("1", "Focus on next window", "Raise it"),
        row("2", "Raise it", "Focus on next window"),
        row("3", "Alone", ""),
    ];
    s.metrics
        .put(Metric::KeysShortcuts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let rt = app(s, (1040.0, 1200.0));
    let said: Vec<_> = texts(&rt).into_iter().filter(|t| t.starts_with("Also: ")).collect();
    assert_eq!(said, ["Also: Raise it"]);
}

/// What is heard in a recording is chosen, and no longer said beside each button.
#[test]
fn the_sound_of_recordings_is_chosen() {
    let mut rt = app(machine(Hub::Capture), (1040.0, 1400.0));
    assert!(!texts(&rt).iter().any(|t| t.contains("Includes sound")));
    press(&mut rt, "capture.recording_sound-trigger");
    settle(&mut rt);
    let both = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Desktop and microphone")).unwrap().rect;
    let (x, y) = (both[0] + both[2] / 2.0, both[1] + both[3] / 2.0);
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(&mut rt);
    let asked = asked(&mut rt);
    assert_eq!((&asked["key"], &asked["value"]), (&json!("capture.recording_sound"), &json!("both")));
}

/// A recording that is to have the microphone says when that won't be heard, in the room of what it says else.
#[test]
fn a_muted_microphone_is_told_before_recording() {
    let row = |sound: &str, muted: bool, volume: f64, width: f32| {
        let mut s = machine(Hub::Capture);
        s.metrics.put(Metric::CaptureRecordingSound, single(State::Ok, Value::Text(sound.into())));
        s.metrics.put(Metric::AudioMicrophoneMuted, single(State::Ok, Value::Flag(muted)));
        s.metrics.put(Metric::AudioMicrophoneVolume, single(State::Ok, Value::Number(volume)));
        let rt = app(s, (width, 1400.0));
        let said = texts(&rt).into_iter().find(|t| t.contains("microphone") && t.contains("Sound page"));
        (said, rect_of(&rt, "/capture.recording_sound")[3])
    };
    let shown = atmos::pages::metrics(Hub::Capture);
    assert!([Metric::AudioMicrophoneMuted, Metric::AudioMicrophoneVolume].iter().all(|m| shown.contains(m)));
    for width in [1040.0, 560.0] {
        let (none, high) = row("desktop", true, 0.0, width);
        assert_eq!(none, None);
        assert_eq!(row("both", false, 50.0, width), (None, high));
        assert_eq!(row("both", true, 50.0, width), (Some("Your microphone is muted on the Sound page.".into()), high));
        let silent = "Your microphone volume is 0% on the Sound page.";
        assert_eq!(row("microphone", false, 0.0, width), (Some(silent.into()), high));
    }
}

/// A machine without a microphone or speakers says so once for each, and what needs them can't be pressed.
#[test]
fn missing_sound_devices_are_told_once() {
    let without = |hub: Hub, width: f32| {
        let mut s = machine(hub);
        let none = |why: &str| Reading { state: State::Unavailable, reason: Some(why.into()), ..Reading::default() };
        let of_microphone = [Metric::AudioInput, Metric::AudioMicrophoneVolume, Metric::AudioMicrophoneMuted];
        for metric in of_microphone.into_iter().chain([Metric::AudioMicrophoneUse]) {
            s.metrics.put(metric, none("no microphone"));
        }
        for metric in [Metric::AudioOutput, Metric::AudioVolume, Metric::AudioMuted] {
            s.metrics.put(metric, none("no speakers or headphones"));
        }
        s.metrics.put(Metric::CaptureRecordingSound, single(State::Ok, Value::Text("both".into())));
        app(s, (width, 1400.0))
    };
    let count = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().filter(|t| *t == what).count();
    for width in [1040.0, 560.0] {
        let mut rt = without(Hub::Sound, width);
        for what in
            ["No microphone", "No speakers or headphones", "Needs a microphone.", "Needs speakers or headphones."]
        {
            assert_eq!(count(&rt, what), 1, "{what}: {:?}", texts(&rt));
        }
        for button in ["audio.test button", "audio.test_microphone button"] {
            press(&mut rt, button);
        }
        assert!(rt.state.metrics.unsent.is_empty());
        assert_eq!(count(&without(Hub::Capture, width), "No microphone is connected."), 1);
        assert_eq!(count(&without(Hub::Home, width), "No speakers or headphones"), 1);
    }
}

/// The desktop has one command to begin and to end a recording, so "Record" would end the one that runs.
#[test]
fn a_recording_is_not_ended_by_another() {
    let recording = |on: bool| single(State::Ok, Value::Flag(on));
    let mut s = machine(Hub::Capture);
    s.metrics.put(Metric::CaptureRecording, recording(true));
    let mut rt = app(s, (1040.0, 1400.0));
    let first = "Stop the running recording first.";
    let told = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == first).count();
    let buttons = |rt: &Runtime<AppState>| {
        let all: Vec<_> = rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("Record")).collect();
        all.iter().map(|e| (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0)).collect::<Vec<_>>()
    };
    assert_eq!((told(&rt), buttons(&rt).len()), (2, 2));
    for (x, y) in buttons(&rt) {
        rt.pointer_down(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x, y);
        settle(&mut rt);
    }
    assert!(rt.state.metrics.unsent.is_empty(), "it would end the recording");
    rt.state.metrics.put(Metric::CaptureRecording, recording(false));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), 0);
    let (x, y) = buttons(&rt)[0];
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "capture.record");
}

/// How long a recording has been going on is told as recorders do, and nothing of it once it has ended.
#[test]
fn a_recording_tells_its_length() {
    let mut s = machine(Hub::Capture);
    s.metrics.put(Metric::CaptureRecording, single(State::Ok, Value::Flag(true)));
    let mut rt = app(s, (560.0, 1400.0));
    let status = |rt: &Runtime<AppState>| texts(rt).into_iter().find(|t| t.contains("ecording") && t.contains('·'));
    let row = rect_of(&rt, "/capture.recording");
    assert_eq!(status(&rt), None);
    for (time, told) in [(0.4, "0:00"), (59.9, "0:59"), (134.0, "2:14"), (3729.0, "1:02:09"), (90_000.0, "25:00:00")] {
        rt.state.metrics.put(Metric::CaptureRecordingTime, single(State::Ok, Value::Number(time)));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(status(&rt).unwrap(), format!("Recording · {told}"));
        assert_eq!(rect_of(&rt, "/capture.recording"), row, "nothing moves");
    }
    rt.state.metrics.put(Metric::CaptureRecording, single(State::Ok, Value::Flag(false)));
    rt.invalidate();
    settle(&mut rt);
    assert!(status(&rt).is_none() && texts(&rt).contains(&"Not recording".into()));
}

/// Where captures are saved can be opened from there. A folder that is not there yet says so in its row, and only
/// there.
#[test]
fn the_folder_of_the_captures_opens() {
    let mut rt = app(machine(Hub::Capture), (560.0, 1400.0));
    for (metric, recordings) in [(Metric::CaptureScreenshotFolder, false), (Metric::CaptureRecordingFolder, true)] {
        let row = |rt: &Runtime<AppState>| rect_of(rt, &format!("/{}", metric.name()));
        let was = row(&rt);
        press(&mut rt, &format!("{} open", metric.name()));
        let id = rt.state.metrics.unsent.last().expect("nothing was asked for")["id"].as_u64().unwrap() as u32;
        let value = json!({"recordings": recordings});
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "capture.open_folder", "value": value}));
        rt.state.metrics.answer(id, Err("this folder doesn't exist yet".into()));
        rt.invalidate();
        settle(&mut rt);
        let told = texts(&rt).iter().filter(|t| plain(t) == "This folder doesn't exist yet.").count();
        assert_eq!(told, 1 + usize::from(recordings), "{metric:?}");
        assert_eq!(row(&rt), was, "{metric:?}: it moves");
    }
}

/// Whether the right thing plays can be heard, and not while it is muted.
#[test]
fn the_sound_can_be_tested() {
    let play = "audio.test button";
    let muted = |on: bool| {
        let mut s = machine(Hub::Sound);
        s.metrics.put(Metric::AudioMuted, single(State::Ok, Value::Flag(on)));
        app(s, (1040.0, 900.0))
    };
    let mut rt = muted(true);
    press(&mut rt, play);
    assert!(rt.state.metrics.unsent.is_empty() && texts(&rt).contains(&"Turn off Mute first.".into()));
    let mut rt = muted(false);
    press(&mut rt, play);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "audio.test", "value": {}}));

    // Each says what keeps it from being heard, by the name it has on the page. The microphone needs
    // the sound too, and its own switch isn't the one that is meant then.
    let of = |microphone: (bool, f64), sound: (bool, f64)| {
        let mut s = machine(Hub::Sound);
        let muted = [(Metric::AudioMicrophoneMuted, microphone.0), (Metric::AudioMuted, sound.0)];
        let volumes = [(Metric::AudioMicrophoneVolume, microphone.1), (Metric::AudioVolume, sound.1)];
        for (metric, on) in muted {
            s.metrics.put(metric, single(State::Ok, Value::Flag(on)));
        }
        for (metric, volume) in volumes {
            s.metrics.put(metric, single(State::Ok, Value::Number(volume)));
        }
        app(s, (560.0, 900.0))
    };
    let (fine, muted, silent) = ((false, 40.0), (true, 40.0), (false, 0.0));
    let height = |rt: &Runtime<AppState>, action: &str| rect_of(rt, &format!("/{action}"))[3];
    let usual = of(fine, fine);
    for (microphone, sound, action, first) in [
        (muted, fine, "audio.test_microphone", "Turn off Mute microphone first."),
        (silent, fine, "audio.test_microphone", "Turn up Microphone volume first."),
        (fine, muted, "audio.test_microphone", "Turn off Mute under Output first."),
        (fine, silent, "audio.test_microphone", "Turn up Volume under Output first."),
        (fine, muted, "audio.test", "Turn off Mute first."),
        (fine, silent, "audio.test", "Turn up Volume first."),
        (muted, fine, "audio.test", ""),
        (fine, fine, "audio.test_microphone", ""),
    ] {
        let mut rt = of(microphone, sound);
        press(&mut rt, &format!("{action} button"));
        assert_eq!(rt.state.metrics.unsent.is_empty(), !first.is_empty(), "{first}");
        assert!(first.is_empty() || texts(&rt).iter().any(|t| t == first), "{first}");
        assert_eq!(height(&rt, action), height(&usual, action), "{first} makes the row higher");
    }
}

/// The test of the microphone says when to speak, and when that is over.
#[test]
fn the_microphone_test_says_when_to_speak() {
    let mut s = machine(Hub::Sound);
    for muted in [Metric::AudioMicrophoneMuted, Metric::AudioMuted] {
        s.metrics.put(muted, single(State::Ok, Value::Flag(false)));
    }
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let row = |rt: &Runtime<AppState>| rect_of(rt, "/audio.test_microphone");
    let before = row(&rt);
    // `press` lets a second and a half pass.
    press(&mut rt, "audio.test_microphone button");
    assert!(says(&rt, "Speak now…") && !says(&rt, "Working…"));
    settle(&mut rt);
    settle(&mut rt);
    assert!(says(&rt, "Playing it back…") && !says(&rt, "Speak now…"));
    assert_eq!(row(&rt), before);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(!says(&rt, "Playing it back…") && rt.state.listening.is_none());
}

/// Only what can be taken out is ejected. Its row goes with it, so a toast says that it is safe. Why
/// it failed is told in the row, and nowhere else.
#[test]
fn a_stick_is_ejected() {
    const EJECT: &str = "list disks.drives sdc button 0";
    let toast = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.contains("/toast-"));
    let start = || {
        let mut rt = app(machine(Hub::Disks), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.unsent.clear();
        press(&mut rt, EJECT);
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "disks.eject", "value": {"device": "sdc"}}));
        rt
    };
    let answer = |rt: &mut Runtime<AppState>, answer: Result<String, String>| {
        let id = 1_000_000;
        (id..id + 3).for_each(|id| rt.state.metrics.answer(id, answer.clone()));
        rt.invalidate();
        settle(rt);
    };
    let without = |rt: &mut Runtime<AppState>| {
        let mut drives = rt.state.metrics.get(Metric::DisksDrives).clone();
        drives.rows.retain(|row| row["device"] != "sdc");
        rt.state.metrics.put(Metric::DisksDrives, drives);
        rt.invalidate();
        settle(rt);
    };
    assert_eq!(texts(&start()).iter().filter(|t| *t == "Eject").count(), 1);

    let good = "You can take out Ultra now.";
    let mut rt = start();
    answer(&mut rt, Ok(good.into()));
    without(&mut rt);
    assert!(toast(&rt) && texts(&rt).contains(&good.into()), "{:?}", texts(&rt));
    assert!(rt.find("toast-show").is_none(), "this is its page");

    let mut rt = start();
    answer(&mut rt, Err("a program still uses it".into()));
    assert!(texts(&rt).iter().any(|t| t.contains("still uses it")) && !toast(&rt), "{:?}", texts(&rt));
    without(&mut rt);
    assert!(!toast(&rt), "it was taken out all the same");
}

/// The list of firmware has only what there is an update for. Without any, that is all that can be said.
#[test]
fn no_firmware_updates_says_nothing_about_the_devices() {
    let mut s = machine(Hub::Drivers);
    s.metrics.put(Metric::DriversFirmware, reading(State::Ok, []));
    let all = texts(&app(s, (1040.0, 900.0)));
    assert!(all.contains(&"No firmware updates available".into()), "{all:?}");
    let all = texts(&app(machine(Hub::Drivers), (1040.0, 900.0)));
    assert!(!all.contains(&"No firmware updates available".into()) && all.iter().any(|t| t.contains(" → ")), "{all:?}");
}

/// Containers come and go, each with a network of its own. What the machine is connected with stays put.
#[test]
fn the_address_stands_above_the_adapters() {
    let rt = app(machine(Hub::Network), (1040.0, 2400.0));
    let shown = rt.elements();
    let top = |text: &str| shown.iter().find(|e| e.text.as_deref() == Some(text)).expect(text).rect[1];
    for text in ["IP address", "Router address", "Download speed", "DNS provider", "Speed test"] {
        assert!(top(text) < top("Network adapters"), "{text}");
    }
}

/// Whatever a restart is needed for, it is told in short, with a button to do it. The rest of the row is as it was.
#[test]
fn a_needed_restart_has_a_button() {
    for width in [480.0, 1040.0] {
        let open = |why: &str| {
            let mut s = machine(Hub::System);
            s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text(why.into())));
            app(s, (width, 2000.0))
        };
        let button = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/power.restart button"));
        assert!(!button(&open("No")));
        for (why, said) in [
            ("Yes, the kernel was updated", "Kernel updated"),
            ("Yes, Hyprland was updated", "Hyprland updated"),
            ("Yes, Omarchy asks for it", "Yes"),
        ] {
            let rt = open(why);
            assert!(button(&rt), "{why}");
            let all = rt.elements();
            let told = all.iter().find(|e| e.text.as_deref() == Some(said)).expect(said);
            let needs = rune::text::advance(said, atmos::theme::type_::VALUE);
            assert!(told.rect[2] >= needs - 0.5, "{said} is cut off at {width}");
        }
    }
}

/// Omarchy plays no intro video while windows aren't animated. The switch can still be set, and says so.
#[test]
fn intro_videos_need_animations() {
    let said = |on: Option<bool>| {
        let mut s = machine(Hub::Appearance);
        let animations = on.map_or_else(Reading::default, |on| single(State::Ok, Value::Flag(on)));
        s.metrics.put(Metric::WindowsAnimations, animations);
        let rt = app(s, (1040.0, 2000.0));
        let all = rt.elements();
        let of = |e: &&rune::ElementInfo| e.path.contains("/appearance.wallpaper_intros/");
        all.iter()
            .filter(of)
            .filter_map(|e| e.text.clone())
            .any(|text| text.contains("Not played while Animations is off"))
    };
    assert_eq!([Some(true), Some(false), None].map(said), [false, true, false]);
}

/// Where the dock is and what it looks like doesn't matter while it is never shown. Both can still be set.
#[test]
fn a_dock_that_is_never_shown_says_so() {
    let said = |shown: &str| {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::DockVisibility, single(State::Ok, Value::Text(shown.into())));
        let rt = app(s, (1040.0, 2000.0));
        let all = rt.elements();
        let says = |e: &&rune::ElementInfo| e.text.as_deref().is_some_and(|t| plain(t).contains("dock is never shown"));
        all.iter().filter(says).count()
    };
    assert_eq!(["always", "first-app", "hidden", "off"].map(said), [0, 0, 0, 2]);
}

/// With a battery there are two power profiles, and Omarchy changes from one to the other. Until the battery is
/// read, it is as it was the last time.
#[test]
fn a_laptop_remembers_two_power_profiles() {
    let said = |state: State, missing: bool| {
        let mut s = machine(Hub::Power);
        let known = single(state, Value::Number(80.0));
        s.metrics.put(Metric::BatteryCharge, known);
        s.prefs.missing.clear();
        if missing {
            s.prefs.missing.insert(Metric::BatteryCharge.name().into(), "no battery".into());
        }
        let texts = texts(&app(s, (1040.0, 2000.0)));
        let says = |words: &str| texts.iter().any(|t| plain(t) == words);
        let two = says("Remembered separately for battery and wall power.");
        assert_ne!(two, says("Balances speed and power use."), "{texts:?}");
        two
    };
    assert!(said(State::Ok, false) && said(State::Stale, false));
    assert!(!said(State::Unavailable, false) && !said(State::Pending, true));
}

/// Nothing is seen of what a hidden bar looks like. What is for a bar on another side says that instead, and the
/// side still counts: panels that are opened with a shortcut appear there.
#[test]
fn a_hidden_bar_says_so() {
    let said = |visible: bool, side: &str| {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::BarVisible, single(State::Ok, Value::Flag(visible)));
        s.metrics.put(Metric::BarPosition, single(State::Ok, Value::Text(side.into())));
        let rt = app(s, (1040.0, 2000.0));
        let says = |e: &rune::ElementInfo| {
            e.text.as_deref().is_some_and(|t| plain(t) == "Not visible while the bar is hidden.")
        };
        let at: Vec<_> = rt.elements().into_iter().filter(says).map(|e| e.path).collect();
        let of = |metric: &&str| at.iter().any(|path| path.contains(&format!("/{metric}/")));
        let all = ["bar.position", "bar.background", "bar.height", "bar.width", "bar.clock", "bar.clock_side"];
        all.into_iter().filter(of).collect::<Vec<_>>()
    };
    assert!(said(true, "top").is_empty());
    assert_eq!(said(false, "top"), ["bar.background", "bar.height", "bar.clock"]);
    assert_eq!(said(false, "left"), ["bar.background", "bar.width", "bar.clock_side"]);
}

/// Floating windows have the size that they are given, alone or not.
#[test]
fn a_floating_window_is_not_kept_square() {
    let said = |layout: &str| {
        let mut s = machine(Hub::Windows);
        s.metrics.put(Metric::WindowsLayout, single(State::Ok, Value::Text(layout.into())));
        texts(&app(s, (1040.0, 2000.0))).iter().any(|t| plain(t) == "Not used while the tiling layout is Floating.")
    };
    assert_eq!(["dwindle", "floating"].map(said), [false, true]);
}

/// Glass is what Hyprland blurs. Without that it is only see-through, and the setting says why.
#[test]
fn glassy_says_when_nothing_is_blurred() {
    for (hub, metric, glass, says) in [
        (Hub::Windows, Metric::WindowsTransparency, "glassy", "Glassy doesn't blur while Blur is turned off."),
        (Hub::Bar, Metric::BarBackground, "glassy", "Glassy doesn't blur while Blur is off on the Windows page."),
        (Hub::Bar, Metric::DockBackground, "auto", "Glassy doesn't blur while Blur is off on the Windows page."),
    ] {
        for (looks, blur, said) in [(glass, false, true), (glass, true, false), ("opaque", false, false)] {
            let mut s = machine(hub);
            for other in [Metric::WindowsTransparency, Metric::BarBackground, Metric::DockBackground] {
                s.metrics.put(other, single(State::Ok, Value::Text("opaque".into())));
            }
            s.metrics.put(metric, single(State::Ok, Value::Text(looks.into())));
            s.metrics.put(Metric::WindowsBlur, single(State::Ok, Value::Flag(blur)));
            let there = texts(&app(s, (1040.0, 3000.0))).iter().any(|text| plain(text) == says);
            assert_eq!(there, said, "{metric:?} {looks}, blur {blur}");
        }
    }
}

/// The clock has one format for a bar along the screen and one for a bar on its side. The one that isn't
/// used says so.
#[test]
fn the_clock_of_the_other_kind_of_bar_says_so() {
    let said = |side: &str| {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::BarPosition, single(State::Ok, Value::Text(side.into())));
        let rt = app(s, (1040.0, 2000.0));
        let hint = |key: &str| {
            let of = |e: &rune::ElementInfo| e.path.contains(&format!("/{key}/")) && e.text.is_some();
            let mut texts = rt.elements().into_iter().filter(of).filter_map(|e| e.text);
            texts.any(|text| plain(&text).starts_with("Only used"))
        };
        [hint("bar.clock"), hint("bar.clock_side")]
    };
    assert_eq!(
        ["top", "bottom", "left", "right"].map(said),
        [[false, true], [false, true], [true, false], [true, false]]
    );
}

/// Apps are added to the dock and removed from it on the Bar page. One that comes back has its old place.
#[test]
fn apps_of_the_dock_are_chosen() {
    let mut s = machine(Hub::Bar);
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let app = |id: &str, name: &str| json!({"id": id, "name": name, "comment": "", "source": "", "icon": "", "at_login": false});
    s.metrics.put(
        Metric::AppsInstalled,
        table(json!([app("firefox", "Firefox"), app("folio", "Folio"), app("foot", "Foot")])),
    );
    s.metrics.put(Metric::DockPinned, table(json!([{"id": "folio"}, {"id": "gone"}, {"id": "foot"}])));
    let mut rt = self::app(s, (1040.0, 2400.0));
    let row = |rt: &Runtime<AppState>, id: &str| {
        let texts = rt.elements().into_iter().filter(|e| e.path.contains(&format!("/list dock.pinned {id}/")));
        texts.filter_map(|e| e.text).map(|t| plain(&t)).collect::<Vec<_>>()
    };
    assert_eq!(row(&rt, "folio"), ["Folio", "Remove"]);
    assert_eq!(row(&rt, "gone"), ["gone", "Not an installed app", "Remove"]);
    // The preview has them, and the button of all apps before them.
    assert_eq!(rt.elements().iter().filter(|e| e.path.contains("/shelf/app-")).count(), 4);

    press(&mut rt, "list dock.pinned foot button 0");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "dock.unpin", "value": {"id": "foot"}}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt)["value"], json!({"id": "foot", "at": 2}));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.tell(1.0);
    assert_eq!(rt.state.toasts.last().unwrap().text, "Foot is in the dock again");

    // Only those that aren't there yet are offered.
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list dock.pinned add App-trigger");
    assert!(rt.find("option-firefox").is_some() && rt.find("option-folio").is_none());
    // More than a few have a search, and icons all the same.
    let many: Vec<_> = (0..30).map(|i| app(&format!("app{i}"), &format!("App {i}"))).collect();
    let icon = json!({"id": "firefox", "name": "Firefox", "comment": "", "source": "", "icon": "/none.png", "at_login": false});
    rt.state.metrics.put(Metric::AppsInstalled, table(json!([vec![icon], many].concat())));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.elements().iter().any(|e| e.path.contains("option-firefox/") && e.path.ends_with("/icon")));
    press(&mut rt, "option-firefox");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "dock.pin", "value": {"id": "firefox"}}));
}

/// The apps of the dock are dragged to their places by their icons, or moved by the keyboard or from their menus. They
/// are there at once, also after several moves, and undo puts them back.
#[test]
fn apps_of_the_dock_are_moved() {
    let mut s = machine(Hub::Bar);
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let ids = ["folio", "foot", "maps", "notes"];
    let app = |id: &&str| json!({"id": id, "name": id, "comment": "", "source": "", "icon": "", "at_login": false});
    // One is not there any more, which its row says in a second line.
    let there = ids.iter().filter(|id| **id != "maps").map(app);
    s.metrics.put(Metric::AppsInstalled, table(json!(there.collect::<Vec<_>>())));
    let pinned = |ids: &[&str]| table(json!(ids.iter().map(|id| json!({"id": id})).collect::<Vec<_>>()));
    s.metrics.put(Metric::DockPinned, pinned(&ids));
    let mut rt = self::app(s, (1040.0, 2400.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let y = |rt: &Runtime<AppState>, id: &str| rect_of(rt, &format!("/list dock.pinned {id}"))[1];
    let order = |rt: &Runtime<AppState>| {
        let mut all = ids;
        all.sort_by(|a, b| y(rt, a).total_cmp(&y(rt, b)));
        all
    };
    let done = |rt: &mut Runtime<AppState>, n: u32, how: Result<String, String>| {
        rt.state.metrics.answer(1_000_000 + n, how);
        rt.invalidate();
        settle(rt);
    };
    assert_eq!(order(&rt), ids);
    let first = y(&rt, "folio");
    let [x, top, w, h] = rect_of(&rt, "/list dock.pinned folio/icon");
    let (x, from) = (x + w / 2.0, top + h / 2.0);
    let drag = |rt: &mut Runtime<AppState>, by: f32| {
        rt.pointer_move(x, from);
        rt.pointer_down(x, from);
        for step in 1..=10 {
            rt.pointer_move(x, from + by * step as f32 / 10.0);
            rt.frame(1.0 / 60.0);
        }
    };
    drag(&mut rt, 110.0);
    assert!((y(&rt, "folio") - first - 110.0).abs() < 1.0, "it isn't where the pointer is");
    settle(&mut rt);
    // The line below each is where the row ends, though they aren't all as high.
    let lines = rt.elements().into_iter().filter(|e| e.path.contains("section-5/") && e.path.contains("/sep-"));
    let lines: Vec<_> = lines.map(|e| e.rect[1]).collect();
    for id in ["foot", "maps"] {
        let [_, y, _, h] = rect_of(&rt, &format!("/list dock.pinned {id}"));
        assert!(lines.iter().any(|line| (line - y - h).abs() < 1.0), "{id}: {lines:?}, {}", y + h);
    }
    rt.pointer_up(x, from + 110.0);
    settle(&mut rt);
    let moved = |id: &str, at: usize| json!({"op": "actions.run", "key": "dock.move", "value": {"id": id, "at": at}});
    assert_eq!(asked(&mut rt), moved("folio", 2));
    assert_eq!(order(&rt), ["foot", "maps", "folio", "notes"]);
    assert!((y(&rt, "foot") - first).abs() < 1.0, "the places stay the same");

    // From its menu, before the first is done.
    let [x, top, w, h] = rect_of(&rt, "/list dock.pinned foot");
    rt.secondary_down(x + w / 2.0, top + h / 2.0);
    rt.secondary_up(x + w / 2.0, top + h / 2.0);
    settle(&mut rt);
    let words = texts(&rt);
    assert!(["Move up", "Move down", "Copy name"].iter().all(|does| words.iter().any(|w| plain(w) == *does)));
    let down =
        rt.elements().into_iter().find(|e| e.text.as_deref().map(plain).as_deref() == Some("Move down")).unwrap();
    let [x, top, w, h] = down.rect;
    rt.pointer_move(x + w / 2.0, top + h / 2.0);
    rt.pointer_down(x + w / 2.0, top + h / 2.0);
    rt.pointer_up(x + w / 2.0, top + h / 2.0);
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);
    assert_eq!(asked(&mut rt), moved("foot", 1));
    done(&mut rt, 1, Ok(String::new()));
    done(&mut rt, 2, Ok(String::new()));
    rt.state.metrics.put(Metric::DockPinned, pinned(&["maps", "foot", "folio", "notes"]));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);

    // The last one goes no further, and one that is only pressed stays.
    let [x, top, w, h] = rect_of(&rt, "/list dock.pinned maps/icon");
    rt.pointer_move(x + w / 2.0, top + h / 2.0);
    rt.pointer_down(x + w / 2.0, top + h / 2.0);
    rt.pointer_up(x + w / 2.0, top + h / 2.0);
    settle(&mut rt);
    let alt = Mods { alt: true, ..Mods::default() };
    let held = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.contains("dock.pinned notes"));
    for _ in 0..200 {
        if !held(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(held(&rt));
    rt.key(KeyEvent { key: Key::Down, mods: alt });
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);
    rt.key(KeyEvent { key: Key::Up, mods: alt });
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "notes", "folio"]);
    assert!(announced(&rt).contains(&"notes, 3 of 4".to_string()));

    assert_eq!(asked(&mut rt), moved("notes", 2));

    // It didn't work: it is where it was, and says why.
    done(&mut rt, 3, Err("Omarchy didn't answer".into()));
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);
    assert!(texts(&rt).iter().any(|text| plain(text).contains("Omarchy didn't answer")));

    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), moved("foot", 0));
}

/// How apps of the dock are moved is said where there are several, and none can be added where there is no dock. The
/// next time the page keeps the room for what there is.
#[test]
fn the_dock_offers_only_what_can_be_done() {
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let none = Reading { reason: Some("there is no dock".into()), ..reading(State::Unavailable, []) };
    let pinned = |ids: &[&str]| table(json!(ids.iter().map(|id| json!({"id": id})).collect::<Vec<_>>()));
    for (now, moves, adds) in [
        (pinned(&[]), false, true),
        (pinned(&["a"]), false, true),
        (pinned(&["a", "b"]), true, true),
        (none, false, false),
    ] {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::AppsInstalled, table(json!([])));
        s.metrics.put(Metric::DockPinned, now);
        let mut rt = app(s, (1040.0, 2400.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let has = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|text| plain(text).starts_with(what));
        assert_eq!((has(&rt, "Drag an app"), has(&rt, "Add an app")), (moves, adds));
        rt.state.metrics.put(Metric::DockPinned, reading(State::Pending, []));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(has(&rt, "Drag an app"), moves, "while it is read");
    }
}

/// An app can be added to the dock where all of them are listed, too: from the menu of a right-click. What came of it
/// is told, as nothing on that page shows it.
#[test]
fn an_app_is_added_to_the_dock_from_its_menu() {
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let mut s = machine(Hub::Applications);
    let firefox = json!({"id": "firefox", "name": "Firefox", "comment": "Browse the web", "source": "", "icon": "", "at_login": false});
    s.metrics.put(Metric::AppsInstalled, table(json!([firefox])));
    s.metrics.put(Metric::DockPinned, table(json!([])));
    let mut rt = app(s, (1040.0, 900.0));
    let menu = |rt: &mut Runtime<AppState>| {
        let [x, y, w, h] = rect_of(rt, "/list apps.installed firefox");
        rt.secondary_down(x + w / 2.0, y + h / 2.0);
        rt.secondary_up(x + w / 2.0, y + h / 2.0);
        settle(rt);
        let all = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/"));
        let all = all.filter(|e| e.path.ends_with("/name") || e.path.contains("/edge"));
        all.map(|e| e.text.map_or("-".into(), |text| plain(&text))).collect::<Vec<_>>()
    };
    assert_eq!(menu(&mut rt), ["Open", "Add shortcut", "-", "Add to the dock", "-", "Copy name", "Copy details"]);
    press(&mut rt, "offer-2");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "dock.pin", "value": {"id": "firefox"}}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.tell(1.0);
    assert_eq!(rt.state.toasts.last().unwrap().text, "Firefox was added to the dock");

    rt.state.toasts.clear();
    rt.state.metrics.put(Metric::DockPinned, table(json!([{"id": "firefox"}])));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(menu(&mut rt)[3], "Remove from the dock");
    press(&mut rt, "offer-2");
    assert_eq!(asked(&mut rt)["key"], "dock.unpin");
    rt.state.metrics.answer(1_000_002, Err("it was not possible".into()));
    rt.state.tell(2.0);
    assert!(rt.state.toasts.last().unwrap().failed);

    rt.state.toasts.clear();
    rt.state.metrics.put(Metric::DockPinned, reading(State::Unavailable, []));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(menu(&mut rt), ["Open", "Add shortcut", "-", "Copy name", "Copy details"], "there is no dock");
}

/// What a machine can't do is told in the row of its button, which can't be pressed then.
#[test]
fn a_machine_that_cannot_hibernate_says_why() {
    let mut s = machine(Hub::Power);
    for metric in [Metric::PowerHibernation, Metric::PowerFirmwareSettings] {
        s.metrics.put(metric, single(State::Ok, Value::Text("Available".into())));
    }
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "power.hibernate button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "power.hibernate", "value": {}}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    // That one closes everything, and asks first.
    press(&mut rt, "power.firmware button");
    assert!(rt.state.metrics.unsent.is_empty() && matches!(rt.state.overlay, Some(Overlay::Dialog(_))));

    for (reason, says) in [
        ("the kernel doesn't allow hibernation", "The kernel doesn't allow this."),
        ("this machine can't sleep", "This machine can't sleep."),
        ("Omarchy has turned sleep off on this machine", "Omarchy has turned sleep off on this machine."),
    ] {
        let mut s = machine(Hub::Power);
        let none = |reason: &str| Reading { reason: Some(reason.into()), ..reading(State::Unavailable, []) };
        s.metrics.put(Metric::PowerHibernation, none(reason));
        let sleeps = reason.ends_with("hibernation");
        if !sleeps {
            s.metrics.put(Metric::IdleSuspend, none(reason));
        }
        s.metrics.put(Metric::PowerFirmwareSettings, none("no UEFI firmware"));
        let mut rt = app(s, (1040.0, 1200.0));
        let texts: Vec<_> = texts(&rt).iter().map(|text| plain(text)).collect();
        for says in [says, "Needs a machine with UEFI firmware."] {
            assert!(texts.iter().any(|text| text == says), "{says}: {texts:?}");
        }
        let told = texts.iter().filter(|text| *text == says).count();
        assert_eq!(told, if sleeps { 1 } else { 2 }, "Suspend says it too, unless only hibernating needs more");
        let suspend = (!sleeps).then_some("power.suspend button");
        for button in ["power.hibernate button", "power.firmware button"].into_iter().chain(suspend) {
            if let Some((x, y)) = rt.find(button) {
                rt.pointer_move(x, y);
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                settle(&mut rt);
            }
        }
        assert!(rt.state.metrics.unsent.is_empty() && rt.state.overlay.is_none());
    }

    // Where it only has to be set up, that is what its button does.
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Power);
        let high = rect_of(&app(machine(Hub::Power), (width, 1200.0)), "/power.shut_down")[1];
        let reason = Some("hibernation is not set up".into());
        s.metrics.put(Metric::PowerHibernation, Reading { reason, ..reading(State::Unavailable, []) });
        let mut rt = app(s, (width, 1200.0));
        assert!(texts(&rt).contains(&"Set up".into()));
        assert_eq!(rect_of(&rt, "/power.shut_down")[1], high, "what is below it moved at {width}");
        press(&mut rt, "power.hibernate button");
        assert_eq!(asked(&mut rt)["key"], "power.set_up_hibernation");
    }
}

/// Hibernation takes as much of the drive as there is memory, which nobody would look for on another page. Where it
/// takes none, there is nothing to remove.
#[test]
fn the_space_of_hibernation_can_be_had_back() {
    for (takes, button) in [("134 GB", true), ("Not in use", true), ("None", false)] {
        let mut s = machine(Hub::Power);
        s.metrics.put(Metric::PowerHibernationSpace, single(State::Ok, Value::Text(takes.into())));
        let mut rt = app(s, (560.0, 1400.0));
        assert!(texts(&rt).contains(&takes.into()), "{takes}: {:?}", texts(&rt));
        assert_eq!(rt.find("power.remove_hibernation button").is_some(), button, "{takes}");
        if button {
            press(&mut rt, "power.remove_hibernation button");
            assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&mut rt)["key"], "power.remove_hibernation");
        }
    }
}

/// What was deleted still takes room, which is no use to know without a way to have it back. That asks first, as
/// nothing brings those files back.
#[test]
fn the_trash_is_emptied_after_a_question() {
    for (takes, button) in [("27.4 GB", true), ("Empty", false)] {
        let mut s = machine(Hub::Disks);
        s.metrics.put(Metric::DisksTrash, single(State::Ok, Value::Text(takes.into())));
        let mut rt = app(s, (560.0, 1400.0));
        assert!(texts(&rt).contains(&takes.into()), "{takes}: {:?}", texts(&rt));
        assert_eq!(rt.find("disks.empty_trash button").is_some(), button, "{takes}");
        if button {
            press(&mut rt, "disks.empty_trash button");
            assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&mut rt)["key"], "disks.empty_trash");
        }
    }
}

/// While Do Not Disturb is on a test banner would never be seen, so its row says what to do first. Those that it
/// hid can still be looked at.
#[test]
fn a_test_banner_waits_for_do_not_disturb() {
    let mut rt = app(machine(Hub::Notifications), (1040.0, 900.0));
    for (on, asks) in [(false, 1), (true, 0)] {
        rt.state.metrics.put(Metric::NotificationsDoNotDisturb, single(State::Ok, Value::Flag(on)));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "notifications.test button");
        assert_eq!(rt.state.metrics.unsent.drain(..).count(), asks, "{on}");
        assert_eq!(texts(&rt).contains(&"Turn off Do Not Disturb first.".into()), on);
    }
    press(&mut rt, "notifications.show_recent button");
    assert_eq!(asked(&mut rt)["key"], "notifications.show_recent");
}

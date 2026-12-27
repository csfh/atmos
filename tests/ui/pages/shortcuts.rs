//! The page of the keyboard shortcuts.

use crate::{app, machine, plain, reading, settle, spoken, texts};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Keys have the names that people know, and are found by them.
#[test]
fn keys_have_the_names_on_them() {
    let rows = [
        json!({"id": "a", "keys": "Alt + AudioRaiseVolume", "does": "Louder", "also": []}),
        json!({"id": "b", "keys": "Alt_R", "does": "Dictate", "also": []}),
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
    let row = |keys: &str, does: &str| json!({"id": keys, "keys": keys, "does": does, "also": []});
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
    let row = |keys: String, does: String| json!({"id": keys, "keys": keys, "does": does, "also": []});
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
    let row = |keys: &str, does: &str, group: Option<&str>| json!({"id": keys, "keys": keys, "does": does, "also": [], "group": group});
    let mut rows = vec![
        row("AudioMute", "Mute", Some("media")),
        row("Super + D", "Desks", None),
        row("Super + Z", "New one of Omarchy", Some("unheard of")),
        row("Super + Enter", "Terminal", Some("apps")),
        row("Super + W", "Close window", Some("windows")),
        json!({"id": "Super + Y", "keys": "Super + Y", "does": "Notes", "also": [], "command": "foot"}),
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
    let row = |id: &str, keys: &str, does: &str, also: &[&str]| json!({"id": id, "keys": keys, "does": does, "also": also, "group": "windows"});
    let mut rows = vec![
        row("a", "Alt + Shift + Tab", "Raise it", &["Previous window"]),
        row("b", "Alt + Tab", "Next window", &["Raise it"]),
        row("c", "Alt + Shift + Tab", "Previous window", &["Raise it"]),
        row("d", "Alt + Tab", "Raise it", &["Next window"]),
        row("e", "Alt + Space", "Dictate", &["Keep menus closed"]),
        json!({"id": "f", "keys": "Alt + Space", "does": "Keep menus closed", "also": ["Dictate"]}),
        row("g", "Super + D", "Dictate", &[]),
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
    let row = |keys: &str, does: &str, also: &[&str]| json!({"id": keys, "keys": keys, "does": does, "also": also});
    let rows = [
        row("Super + W", "Close window", &[]),
        row("Alt + Tab", "Next window", &["Raise it"]),
        row("Super + Q", "Close window", &[]),
        row("Super + N", "Next window", &[]),
        row("Super + F4", "Close window", &[]),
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
        row("KbdBrightnessDown", does[0], &[]),
        row("Ctrl + MonBrightnessDown", does[0], &[]),
        row("KbdBrightnessUp", does[1], &[]),
        row("Ctrl + MonBrightnessUp", does[1], &[]),
        row("Super + Ctrl + Shift + Space", does[2], &[]),
        row("Super + Ctrl + T", does[2], &[]),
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

/// Keys that do several things at once say so in the one row that they have.
#[test]
fn shared_shortcuts_say_what_else_they_do() {
    let mut s = machine(Hub::Keybindings);
    let row = |id: &str, does: &str, also: &[&str]| json!({"id": id, "keys": "Alt + Tab", "does": does, "also": also});
    let rows = [
        row("1", "Focus on next window", &["Raise it"]),
        row("2", "Raise it", &["Focus on next window"]),
        row("3", "Alone", &[]),
    ];
    s.metrics
        .put(Metric::KeysShortcuts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let rt = app(s, (1040.0, 1200.0));
    let said: Vec<_> = texts(&rt).into_iter().filter(|t| t.starts_with("Also: ")).collect();
    assert_eq!(said, ["Also: Raise it"]);
}

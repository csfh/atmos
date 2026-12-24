//! The menu of a text field: what a right click offers to do with its text.

use atmos::metrics::{Metric, Offered};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::clipboard::{MemoryClipboard, memory};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{app, key, machine, plain, press, rect_of, settle, texts, write};

fn right_click(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    settle(rt);
}

/// A window with a clipboard of its own.
fn window(hub: Hub, size: (f32, f32)) -> (Runtime<AppState>, MemoryClipboard) {
    let mut rt = app(machine(hub), size);
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let clipboard = memory();
    rt.use_clipboard(&clipboard);
    (rt, clipboard)
}

fn held(clipboard: &MemoryClipboard) -> String {
    clipboard.text().map(|text| text.to_string()).unwrap_or_default()
}

/// What the menu offers, and whether each can be done.
fn offered(rt: &Runtime<AppState>) -> Vec<(String, bool)> {
    let items = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/") && e.role == "menuitem");
    items.map(|e| (plain(&e.label.unwrap_or_default()), e.opacity > 0.9)).collect()
}

fn can(rt: &Runtime<AppState>) -> Vec<String> {
    offered(rt).into_iter().filter(|(_, can)| *can).map(|(name, _)| name).collect()
}

#[test]
fn a_right_click_in_a_field_offers_what_the_keys_do() {
    for size in [(1040.0, 900.0), (560.0, 420.0)] {
        let (mut rt, clipboard) = window(Hub::Home, size);
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "night light");
        right_click(&mut rt, "search");
        assert_eq!(offered(&rt).len(), 4);
        assert_eq!(can(&rt), ["Paste", "Select all"], "nothing is selected");
        assert!(rt.state.search.focused, "the field keeps the keyboard");

        press(&mut rt, "edit-all");
        assert!(rt.state.editing.is_none() && rt.state.search.focused);
        assert_eq!(rt.state.search.selected(), "night light");
        right_click(&mut rt, "search");
        assert_eq!(can(&rt), ["Cut", "Copy", "Paste"], "all is selected");
        press(&mut rt, "edit-copy");
        assert_eq!((held(&clipboard).as_str(), rt.state.search.text.as_str()), ("night light", "night light"));

        right_click(&mut rt, "search");
        press(&mut rt, "edit-cut");
        assert_eq!((held(&clipboard).as_str(), rt.state.search.text.as_str()), ("night light", ""));
        assert!(rt.state.search_query.is_empty(), "the search follows");

        clipboard.set_text("wallpaper");
        right_click(&mut rt, "search");
        press(&mut rt, "edit-paste");
        assert_eq!((rt.state.search.text.as_str(), rt.state.search_query.as_str()), ("wallpaper", "wallpaper"));
    }
}

#[test]
fn the_menu_of_a_field_is_worked_from_the_keyboard() {
    let (mut rt, clipboard) = window(Hub::Home, (1040.0, 900.0));
    key(&mut rt, Key::Text("/".into()));
    settle(&mut rt);
    write(&mut rt, "sound");
    let open = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::ContextMenu, mods: Mods::default() });
        settle(rt);
        assert!(rt.state.editing.is_some());
    };
    open(&mut rt);
    let menu = rect_of(&rt, "/edit-menu");
    assert!(menu[1] >= rect_of(&rt, "/search")[1], "{menu:?}");
    // Past what can't be done, and no further than the last.
    for _ in 0..3 {
        key(&mut rt, Key::Down);
    }
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.editing.is_none());
    assert_eq!((rt.state.active_hub, rt.state.search.selected()), (Hub::Home, "sound"));
    open(&mut rt);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!((held(&clipboard).as_str(), rt.state.search.text.as_str()), ("sound", ""));

    // Escape closes the menu alone, and typing goes on in the field.
    write(&mut rt, "wall");
    open(&mut rt);
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert_eq!((rt.state.editing.is_some(), rt.state.search.text.as_str()), (false, "wall"));
    open(&mut rt);
    write(&mut rt, "p");
    assert_eq!((rt.state.editing.is_some(), rt.state.search.text.as_str()), (false, "wallp"));
}

/// It lies over the dialog, which stays open when the menu is closed beside it.
#[test]
fn a_password_can_be_pasted_but_not_copied() {
    let (mut rt, clipboard) = window(Hub::Network, (1040.0, 2400.0));
    press(&mut rt, "network.wifi_join button");
    assert!(matches!(rt.state.overlay, Some(Overlay::Dialog(_))));
    clipboard.set_text("correct horse");
    right_click(&mut rt, "dialog-password");
    assert_eq!(can(&rt), ["Paste"]);
    press(&mut rt, "edit-paste");
    assert_eq!(rt.state.typed("dialog-password"), "correct horse");
    assert_eq!(rt.state.typed("dialog-name"), "", "it went where the click was");

    press(&mut rt, "dialog-password");
    key(&mut rt, Key::Command('a'));
    right_click(&mut rt, "dialog-password");
    assert_eq!(can(&rt), ["Paste"], "a password isn't copied");
    // Beside the menu, and beside the dialog too.
    rt.pointer_down(10.0, 890.0);
    rt.pointer_up(10.0, 890.0);
    settle(&mut rt);
    assert!(rt.state.editing.is_none());
    assert!(matches!(rt.state.overlay, Some(Overlay::Dialog(_))));

    // With its field the menu is gone, and doesn't come back with the next.
    right_click(&mut rt, "dialog-name");
    rt.state.dismiss();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.editing.is_none() && rt.find("edit-menu").is_none());
}

/// Those of a list and of a menu are fields like any other.
#[test]
fn every_field_has_the_menu() {
    let (mut rt, clipboard) = window(Hub::Keybindings, (1040.0, 2400.0));
    let row = |i| json!({"id": format!("row-{i}"), "does": format!("Something {i}"), "keys": "Super + F", "also": ""});
    let rows: Vec<_> = (0..40).map(row).collect();
    let read = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    rt.state.metrics.put(Metric::KeysShortcuts, read);
    let mut zones = rt.state.metrics.get(Metric::SystemTimezone).clone();
    zones.options = (0..40).map(|i| Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    rt.state.metrics.put(Metric::SystemTimezone, zones);
    rt.invalidate();
    settle(&mut rt);
    clipboard.set_text("something 27");
    right_click(&mut rt, "list keys.shortcuts");
    press(&mut rt, "edit-paste");
    assert_eq!(rt.state.typed("list keys.shortcuts"), "something 27");
    assert!(texts(&rt).contains(&"1 of 40".into()));

    rt.state.open(Hub::System);
    rt.invalidate();
    settle(&mut rt);
    clipboard.set_text("zone 31");
    press(&mut rt, "system.timezone-trigger");
    let field = rt.elements().into_iter().find(|e| e.path.contains("/menu-find-box/") && e.focused);
    right_click(&mut rt, &field.and_then(|e| e.key).expect("no search"));
    press(&mut rt, "edit-paste");
    assert!(rt.state.overlay.is_some(), "the menu that it is in stays open");
    assert!(rt.find("option-Zone∕31").is_some() && rt.find("option-Zone∕3").is_none());
}

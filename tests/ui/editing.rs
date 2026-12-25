//! The menu of a text field: what a right click offers to do with its text.

use atmos::metrics::{Metric, Offered, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::clipboard::{MemoryClipboard, memory};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{app, asked, key, machine, plain, press, reading, rect_of, settle, single, texts, write};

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

/// The menu of a row says what it copies. Of a password that isn't shown it doesn't copy what stands in its place.
#[test]
fn a_menu_says_what_it_copies() {
    let variable = |name: &str, value: &str, mine: bool, secret: bool| json!({"name": name, "value": value, "mine": mine, "secret": secret});
    let rows = vec![
        variable("EDITOR", "nvim", true, false),
        variable("MY_TOKEN", "a`b`c", true, true),
        variable("GITHUB_TOKEN", "", false, true),
    ];
    for (name, says, copied) in [
        ("EDITOR", "Copy value", "nvim"),
        ("MY_TOKEN", "Copy value for 1 minute", "a`b`c"),
        ("GITHUB_TOKEN", "Copy name", "GITHUB_TOKEN"),
    ] {
        let (mut rt, clipboard) = window(Hub::Environment, (1040.0, 900.0));
        rt.state.metrics.put(Metric::EnvironmentVariables, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        right_click(&mut rt, &format!("list environment.variables {name}"));
        let all = can(&rt);
        assert!(!all.iter().any(|does| does == "Copy details"), "{name}: {all:?}");
        let last = all.iter().rfind(|does| does.starts_with("Copy")).unwrap();
        assert_eq!(last, says, "{name}: {all:?}");
        let at = offered(&rt).iter().position(|(does, _)| does == says).unwrap();
        press(&mut rt, &format!("offer-{at}"));
        assert_eq!(held(&clipboard), copied);
        assert_eq!(is_left(&mut rt, &clipboard), name != "MY_TOKEN", "{name}");
        // And with the button of the row.
        if name != "GITHUB_TOKEN" {
            press(&mut rt, &format!("list environment.variables {name} copy"));
            assert_eq!(held(&clipboard), copied);
            assert_eq!(is_left(&mut rt, &clipboard), name != "MY_TOKEN", "{name}");
            let told = rt.elements().iter().any(|e| e.label.as_deref() == Some("MY_TOKEN copied for 1 minute"));
            assert_eq!(told, name == "MY_TOKEN");
        }
    }
}

/// Whether what was copied stays on the clipboard. What may be a password or key goes after a while, and is kept out
/// of the history of the clipboard.
fn is_left(rt: &mut Runtime<AppState>, clipboard: &MemoryClipboard) -> bool {
    rt.update(|_, tx| tx.clear_secret_clipboard());
    rt.frame(0.0);
    !held(clipboard).is_empty()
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
    assert!(texts(&rt).contains(&"1 of 57".into()));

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

/// A value or a message is copied whole, or the part of it that was selected.
#[test]
fn a_text_can_be_copied_with_the_mouse() {
    let (mut rt, clipboard) = window(Hub::Network, (1040.0, 2400.0));
    let address = Metric::NetworkAddress;
    rt.state.metrics.put(address, single(State::Ok, Value::Text("two words".into())));
    // In a row that holds what was tried, its words kept on one line with other spaces.
    rt.state.metrics.fail(Metric::NetworkDns.name(), "the change of this was not allowed by it".into());
    rt.invalidate();
    settle(&mut rt);
    right_click(&mut rt, "network.address value");
    assert_eq!(can(&rt), ["Copy"]);
    press(&mut rt, "offer-0");
    assert_eq!(held(&clipboard), "two words");
    assert!(rt.state.context.is_none());

    // A word of it, by a double click.
    let (x, y) = rt.find("network.address value").unwrap();
    let left = rect_of(&rt, "/network.address value")[0] + 4.0;
    rt.pointer_down(x, y - 400.0);
    rt.pointer_up(x, y - 400.0);
    settle(&mut rt);
    for _ in 0..2 {
        rt.pointer_down(left, y);
        rt.pointer_up(left, y);
        rt.frame(1.0 / 60.0);
    }
    right_click(&mut rt, "network.address value");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!((held(&clipboard).as_str(), rt.state.context.is_none()), ("two", true));

    right_click(&mut rt, &format!("{} outcome", Metric::NetworkDns.name()));
    press(&mut rt, "offer-0");
    assert_eq!(held(&clipboard), "The change of this was not allowed by it.");

    // Escape and a press beside it close it, and change nothing.
    for by_key in [true, false] {
        right_click(&mut rt, "network.address value");
        assert!(rt.state.context.is_some());
        if by_key {
            key(&mut rt, Key::Escape);
        } else {
            rt.pointer_down(10.0, 2390.0);
            rt.pointer_up(10.0, 2390.0);
        }
        settle(&mut rt);
        assert!(rt.state.context.is_none() && rt.state.active_hub == Hub::Network);
    }
}

/// Any entry of a list, by its name or by what stands below it. The row that the menu is about is lit.
#[test]
fn an_entry_of_a_list_can_be_copied() {
    let (mut rt, clipboard) = window(Hub::Software, (1040.0, 900.0));
    let long = "a-package-with-a-name-that-is-much-too-long-to-be-shown-in-full-beside-its-version-and-its-size-here";
    let row =
        |name: &str, about: &str| json!({"name": name, "version": "1", "about": about, "size": 1.0, "source": "x"});
    let rows = [row(long, "What it is for"), row("silent", "")];
    let read = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    rt.state.metrics.put(Metric::SoftwarePackages, read);
    rt.invalidate();
    settle(&mut rt);
    let key = format!("list software.packages {long}");
    let fill = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with(&format!("/{key}"))).expect("no row").fill
    };
    let plain = fill(&rt);
    right_click(&mut rt, &key);
    assert_eq!(can(&rt), ["Copy name", "Copy details", "Remove"]);
    press(&mut rt, "offer-0");
    assert_eq!(held(&clipboard), long);
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_eq!(fill(&rt), plain);

    right_click(&mut rt, &key);
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_ne!(fill(&rt), plain, "nothing shows which one it is about");
    super::key(&mut rt, Key::Down);
    super::key(&mut rt, Key::Down);
    super::key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(held(&clipboard), "What it is for");

    right_click(&mut rt, "list software.packages silent");
    assert_eq!(can(&rt), ["Copy name", "Remove"], "there is nothing below it");
}

/// Of a program that crashed the path is copied, and not when that was.
#[test]
fn the_path_of_a_crashed_program_is_copied_alone() {
    let (mut rt, clipboard) = window(Hub::Diagnostics, (1040.0, 3000.0));
    let rows = vec![json!({"name": "paint", "path": "/opt/my paint", "times": 2.0, "notify": true, "last": 1000.0})];
    rt.state.metrics.put(Metric::DiagnosticsCrashes, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    right_click(&mut rt, "list diagnostics.crashes paint");
    let at = can(&rt).iter().position(|does| does == "Copy path").unwrap();
    press(&mut rt, &format!("offer-{at}"));
    assert_eq!(held(&clipboard), "/opt/my paint");
}

/// A row that shows a value lets it be copied wherever it is right-clicked, also where a button is beside it.
#[test]
fn the_value_of_a_row_can_be_copied_from_all_of_it() {
    let rows = [
        (Hub::Network, "network.address", "Copy value"),
        (Hub::System, "system.hostname", "Copy value"),
        (Hub::System, "system.uptime", "Copy value"),
        (Hub::Capture, "capture.screenshot_folder", "Copy path"),
    ];
    for (hub, key, does) in rows {
        let (mut rt, clipboard) = window(hub, (1040.0, 2000.0));
        let metric = Metric::from_name(key).unwrap();
        let value = rt.state.metrics.value(metric).cloned().unwrap();
        right_click(&mut rt, key);
        assert_eq!(can(&rt), [does], "{key}");
        press(&mut rt, "offer-0");
        let said = plain(&atmos::pages::write(metric, &value));
        let path = rt.state.metrics.text(metric).unwrap_or_default();
        assert!([said.as_str(), path].contains(&held(&clipboard).as_str()), "{key}: {}", held(&clipboard));
        assert!(rt.state.overlay.is_none() && rt.state.context.is_none());

        // With nothing to copy there is no menu.
        rt.state
            .metrics
            .put(metric, serde_json::from_value(json!({"state": "unavailable", "reason": "none"})).unwrap());
        rt.invalidate();
        settle(&mut rt);
        if rt.find(key).is_some() {
            right_click(&mut rt, key);
            assert!(!can(&rt).contains(&does.to_string()), "{key}");
        }
    }
}

/// Return belongs to the open menu, and not to the button that has the keyboard below it.
#[test]
fn the_menu_of_an_entry_has_the_keyboard() {
    let (mut rt, clipboard) = window(Hub::Services, (1040.0, 1400.0));
    let row = json!({"name": "web", "about": "Serves pages", "state": "active", "running": true, "failed": false,
        "at_start": false, "can_enable": false});
    let read = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap();
    rt.state.metrics.put(Metric::ServicesUser, read);
    rt.invalidate();
    settle(&mut rt);
    let on =
        |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap_or_default();
    let button = "list services.user web button 1";
    for _ in 0..90 {
        if on(&rt) != button {
            super::key(&mut rt, Key::Tab);
        }
    }
    assert_eq!(on(&rt), button);
    for by_mouse in [false, true] {
        clipboard.set_text("");
        if by_mouse {
            right_click(&mut rt, "list services.user web");
        } else {
            rt.key(KeyEvent { key: Key::ContextMenu, mods: Mods::default() });
            settle(&mut rt);
        }
        assert_eq!(can(&rt), ["Restart", "Copy name", "Copy details", "Stop"]);
        // Opened by a key, it has its first line lit already.
        if by_mouse {
            super::key(&mut rt, Key::Down);
        }
        super::key(&mut rt, Key::Down);
        super::key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(held(&clipboard), "web", "by mouse: {by_mouse}");
        assert!(rt.state.overlay.is_none(), "it pressed the button below");
        assert_eq!(on(&rt), button, "the keyboard goes back to where it was");
    }
}

/// A page is made a favorite in the sidebar without opening it, which a notification says. For the open one its
/// star does. The pages that list the favorites can't be one.
#[test]
fn a_page_can_be_starred_in_the_sidebar() {
    for size in [(1040.0, 900.0), (560.0, 720.0)] {
        let (mut rt, _) = window(Hub::Network, size);
        // The sidebar goes to the open page.
        settle(&mut rt);
        let starred = |rt: &Runtime<AppState>, hub| rt.state.prefs.is_favorite(hub);
        let told = |rt: &Runtime<AppState>| {
            let all = rt.state.toasts.iter().map(|toast| (toast.hub, toast.text.clone(), toast.until.is_some()));
            all.collect::<Vec<_>>()
        };
        for (hub, before, after) in [
            (Hub::Bluetooth, "Add to Favorites", "Added to Favorites"),
            (Hub::Bluetooth, "Remove from Favorites", "Removed from Favorites"),
            (Hub::Power, "Add to Favorites", "Added to Favorites"),
        ] {
            right_click(&mut rt, &format!("nav-{}", hub.slug()));
            assert_eq!(can(&rt), [before]);
            press(&mut rt, "offer-0");
            assert_eq!((rt.state.active_hub, starred(&rt, hub)), (Hub::Network, before.starts_with("Add")));
            assert_eq!(told(&rt), [(hub, after.to_string(), true)], "only the latest, and not for ever");
        }
        rt.state.toasts.clear();
        right_click(&mut rt, "nav-network");
        let menu = rect_of(&rt, "/edit-menu");
        let (name, keys) = (rect_of(&rt, "/offer-0/name"), rect_of(&rt, "/offer-0/shortcut"));
        assert!(name[0] + name[2] + 8.0 <= keys[0] && keys[0] + keys[2] <= menu[0] + menu[2], "{menu:?} {keys:?}");
        press(&mut rt, "offer-0");
        assert!(starred(&rt, Hub::Network) && told(&rt).is_empty() && rt.state.starred, "it is heard");
    }
    let (mut rt, _) = window(Hub::Network, (1040.0, 900.0));
    rt.wheel(100.0, 400.0, 4000.0);
    settle(&mut rt);
    for of in ["nav-home", "nav-favorites"] {
        right_click(&mut rt, of);
        assert!(can(&rt).is_empty() && rt.state.active_hub == Hub::Network);
    }
}

/// What was done to the favorites from the sidebar is undone in the notification that tells of it. One that was
/// taken off is where it was.
#[test]
fn a_page_starred_by_mistake_is_put_back() {
    let (mut rt, _) = window(Hub::Network, (1040.0, 900.0));
    settle(&mut rt);
    [Hub::Sound, Hub::Bluetooth, Hub::Bar].into_iter().for_each(|hub| rt.state.toggle_favorite(hub));
    let all = |rt: &Runtime<AppState>| rt.state.prefs.favorites().collect::<Vec<_>>();
    let before = all(&rt);
    for (hub, words) in [(Hub::Bluetooth, "Removed from Favorites"), (Hub::Power, "Added to Favorites")] {
        right_click(&mut rt, &format!("nav-{}", hub.slug()));
        press(&mut rt, "offer-0");
        assert_eq!(rt.state.toasts[0].text, words);
        assert_ne!(all(&rt), before);
        assert!(rt.find("toast-show").is_none(), "it leads to a page that is in the sidebar");
        press(&mut rt, "toast-undo");
        settle(&mut rt);
        assert_eq!(all(&rt), before);
        assert!(rt.state.toasts.is_empty() && rt.state.active_hub == Hub::Network);
    }
    // Changed by its star since, there is nothing left to undo.
    right_click(&mut rt, "nav-power");
    press(&mut rt, "offer-0");
    rt.state.toggle_favorite(Hub::Power);
    assert!(rt.state.toasts.is_empty() && all(&rt) == before);
}

/// The keys that the list of shortcuts names open the menu of whatever has the keyboard.
#[test]
fn the_keys_for_a_right_click_open_its_menu() {
    let rows = [
        (Hub::Network, "network.address copy", "Copy value"),
        (Hub::Tweaks, "tweaks.swappiness-slider", "Type a value"),
        (Hub::Network, "nav-network", "Add to Favorites"),
    ];
    let (rt, _) = window(Hub::Keybindings, (560.0, 1400.0));
    assert!(texts(&rt).iter().any(|text| plain(text) == "Open the right-click menu"));
    let shifted = KeyEvent { key: Key::Function(10), mods: Mods { shift: true, ..Mods::default() } };
    for (hub, key, first) in rows {
        for pressed in [&shifted, &KeyEvent { key: Key::ContextMenu, mods: Mods::default() }] {
            let (mut rt, _) = window(hub, (1040.0, 1400.0));
            for _ in 0..90 {
                if !rt.elements().iter().any(|e| e.focused && e.key.as_deref() == Some(key)) {
                    super::key(&mut rt, Key::Tab);
                }
            }
            rt.key(pressed.clone());
            settle(&mut rt);
            assert!(can(&rt).first().is_some_and(|name| name.starts_with(first)), "{key}: {:?}", can(&rt));
        }
    }
}

/// The menu of a slider has its default, by its value, and asks for one to be typed, which few would know that
/// Enter does.
#[test]
fn a_right_click_puts_a_slider_back_to_its_default() {
    let slider = "tweaks.swappiness-slider";
    for size in [(1040.0, 1200.0), (560.0, 420.0)] {
        let (mut rt, _) = window(Hub::Tweaks, size);
        let set = |rt: &mut Runtime<AppState>, to: f64| {
            rt.state.metrics.put(Metric::TweaksSwappiness, single(State::Ok, Value::Number(to)));
            rt.invalidate();
            settle(rt);
        };
        // Has atmosd do what it was asked for, and says what that was.
        let done = |rt: &mut Runtime<AppState>| {
            let id = rt.state.metrics.unsent.last().unwrap()["id"].as_u64().unwrap();
            let asked = asked(rt);
            assert_eq!((&asked["op"], &asked["key"]), (&json!("metrics.set"), &json!("tweaks.swappiness")));
            let to = asked["value"].as_f64().unwrap();
            rt.state.metrics.answer(id as u32, Ok(String::new()));
            set(rt, to);
            to
        };
        set(&mut rt, 10.0);
        rt.state.scroll_to = Some("tweaks.swappiness".into());
        rt.invalidate();
        settle(&mut rt);

        // Wherever on its row.
        right_click(&mut rt, "tweaks.swappiness");
        assert_eq!(can(&rt), ["Type a value", "Reset to default (60)"], "{size:?}");
        press(&mut rt, "offer-1");
        settle(&mut rt);
        assert_eq!(done(&mut rt), 60.0);
        assert!(rt.state.context.is_none());

        // There is nothing to put back then.
        right_click(&mut rt, slider);
        assert_eq!(offered(&rt), [("Type a value".into(), true), ("Reset to default (60)".into(), false)]);
        press(&mut rt, "offer-0");
        settle(&mut rt);
        assert!(rt.state.fields["dialog-value"].focused, "it can be typed at once");
        write(&mut rt, "35");
        key(&mut rt, Key::Enter);
        assert_eq!((done(&mut rt), rt.state.overlay.is_none()), (35.0, true));
        assert!(rt.elements().iter().any(|e| e.focused && e.path.ends_with(slider)), "the arrows go on from there");

        // From the keyboard, too.
        key(&mut rt, Key::ContextMenu);
        settle(&mut rt);
        assert_eq!(can(&rt).len(), 2, "{size:?}");
        key(&mut rt, Key::Escape);
        settle(&mut rt);

        // Not while nothing can be set.
        rt.state.metrics.lose(Some("the Atmos service stopped"));
        rt.state.gone = Some((0.0, true));
        rt.invalidate();
        settle(&mut rt);
        right_click(&mut rt, "tweaks.swappiness");
        assert!(rt.state.context.is_none());
    }

    // One without a default has only the first.
    let (mut rt, _) = window(Hub::Windows, (1040.0, 1200.0));
    right_click(&mut rt, "windows.gaps_in-slider");
    assert_eq!(can(&rt), ["Type a value"]);
}

/// What the buttons of a row do is in its menu too, before what copies. It asks first where they do, and can't
/// without the service.
#[test]
fn the_menu_of_a_row_does_what_its_buttons_do() {
    let row =
        json!({"id": "firefox", "name": "Firefox", "comment": "Browse", "source": "", "icon": "", "at_login": false});
    let mut s = machine(Hub::Applications);
    let rows = vec![serde_json::from_value(row).unwrap()];
    s.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    let open = "list apps.installed firefox button 0";
    assert!(rt.find(open).is_some());
    let menu = |rt: &mut Runtime<AppState>, row: &str| {
        let [x, y, w, h] = rect_of(rt, &format!("/{row}"));
        rt.secondary_down(x + w / 3.0, y + h / 2.0);
        rt.secondary_up(x + w / 3.0, y + h / 2.0);
        settle(rt);
        can(rt)
    };
    assert_eq!(menu(&mut rt, "list apps.installed firefox")[0], "Open");
    press(&mut rt, "offer-0");
    assert!(rt.state.context.is_none());
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.open", "value": {"id": "firefox"}}));

    let mut rt = app(machine(Hub::Services), (1040.0, 3000.0));
    let stop = rt.elements().into_iter().find(|e| e.label.as_deref().is_some_and(|label| label.starts_with("Stop: ")));
    let key = stop.unwrap().key.unwrap().to_string();
    let row = key.rsplit_once(" button ").unwrap().0;
    let title = |rt: &Runtime<AppState>| match &rt.state.overlay {
        Some(Overlay::Dialog(dialog)) => dialog.title.clone(),
        _ => String::new(),
    };
    press(&mut rt, &key);
    let asks = title(&rt);
    assert!(asks.starts_with("Stop ") && asks.ends_with('?'), "{asks}");
    rt.state.dismiss();
    rt.invalidate();
    settle(&mut rt);
    let at = menu(&mut rt, row).iter().position(|does| does == "Stop").unwrap();
    press(&mut rt, &format!("offer-{at}"));
    assert_eq!(title(&rt), asks);

    rt.state.dismiss();
    rt.state.metrics.lose(Some("it is gone"));
    rt.state.gone = Some((0.0, true));
    rt.invalidate();
    settle(&mut rt);
    assert!(!menu(&mut rt, row).contains(&"Stop".to_string()));
    assert_eq!(offered(&rt).last(), Some(&("Stop".to_string(), false)));
}

/// What a row has no button of its own for is not left to those who try a right-click: one more button opens the same
/// menu below itself, and has the keyboard again afterwards.
#[test]
fn a_row_with_more_to_do_has_a_button_for_its_menu() {
    let (row, more) = ("list apps.installed firefox", "list apps.installed firefox more");
    for size in [(1040.0, 900.0), (560.0, 900.0)] {
        let (mut rt, _) = window(Hub::Applications, size);
        let app = json!({"id": "firefox", "name": "Firefox", "comment": "Browse", "source": "", "icon": "", "at_login": false, "removes": "package"});
        rt.state.metrics.put(Metric::AppsInstalled, Reading { rows: vec![app], ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        right_click(&mut rt, row);
        let all = offered(&rt);
        assert!(all.iter().any(|(does, _)| does == "Add shortcut"), "{all:?}");
        key(&mut rt, Key::Escape);
        settle(&mut rt);

        press(&mut rt, more);
        assert_eq!(offered(&rt), all);
        let ([x, y, w, h], menu) = (rect_of(&rt, &format!("/{more}")), rect_of(&rt, "/edit-menu"));
        assert!((menu[0] + menu[2] - x - w).abs() < 1.0 && menu[1] >= y + h, "{menu:?} is not below {x} {y}");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.context.is_none());

        // By keyboard, also from a question that is answered with no.
        let focused = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(focused(&rt).as_deref(), Some(more));
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(offered(&rt), all);
        let at = all.iter().position(|(does, _)| does == "Add shortcut").unwrap();
        press(&mut rt, &format!("offer-{at}"));
        assert!(matches!(rt.state.overlay, Some(Overlay::Dialog(_))) && rt.state.context.is_none());
        press(&mut rt, "dialog-cancel");
        assert_eq!(focused(&rt).as_deref(), Some(more));
    }
    // Where the buttons of a row are all there is, there is no other.
    let (rt, _) = window(Hub::Software, (1040.0, 900.0));
    assert!(!rt.elements().iter().any(|e| e.key.as_deref().is_some_and(|key| key.ends_with(" more"))));
}

/// What can be moved by its icon can be moved with that button as well, which keeps the keyboard as it goes along.
#[test]
fn what_can_be_dragged_has_a_button_for_its_menu() {
    let focused = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
    let choose = |rt: &mut Runtime<AppState>, more: &str, does: &str| {
        press(rt, more);
        let at = offered(rt).iter().position(|(offer, can)| offer == does && *can);
        press(rt, &format!("offer-{}", at.unwrap_or_else(|| panic!("no {does}: {:?}", offered(rt)))));
        assert_eq!(focused(rt).as_deref(), Some(more));
    };
    let (mut rt, _) = window(Hub::Favorites, (560.0, 900.0));
    for hub in [Hub::Sound, Hub::Power] {
        rt.state.toggle_favorite(hub);
    }
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.favorites(), [Hub::Sound, Hub::Power]);
    choose(&mut rt, "favorite-sound more", "Move down");
    assert_eq!(rt.state.favorites(), [Hub::Power, Hub::Sound]);
    choose(&mut rt, "favorite-sound more", "Move up");
    assert_eq!(rt.state.favorites(), [Hub::Sound, Hub::Power]);
    // There is no order to one.
    let (mut rt, _) = window(Hub::Favorites, (560.0, 900.0));
    rt.state.toggle_favorite(Hub::Sound);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("star-sound").is_some() && rt.find("favorite-sound more").is_none());

    let (mut rt, _) = window(Hub::Bar, (560.0, 4000.0));
    let ids = ["a", "b"].map(|id| json!({"id": id}));
    rt.state.metrics.put(Metric::DockPinned, Reading { rows: ids.to_vec(), ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    choose(&mut rt, "list dock.pinned a more", "Move down");
    let sent = asked(&mut rt);
    assert_eq!((&sent["key"], &sent["value"]["id"]), (&json!("dock.move"), &json!("a")), "{sent}");
}

/// However little of it there is room for, the whole command is copied, by a button that says what it copies.
#[test]
fn the_command_to_sign_in_is_copied_whole() {
    let command = "ssh -p 22022 somebody.with.a.long.name@192.168.100.215";
    for size in [(1040.0, 900.0), (480.0, 900.0)] {
        let (mut rt, clipboard) = window(Hub::Security, size);
        rt.state.metrics.put(Metric::SecuritySshCommand, single(State::Ok, Value::Text(command.into())));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rect_of(&rt, "/security.ssh_command")[3], 44.0);
        let button = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("security.ssh_command copy"));
        assert_eq!(button.unwrap().label.as_deref(), Some("Copy SSH sign-in command"));
        press(&mut rt, "security.ssh_command copy");
        assert_eq!(held(&clipboard), command);
    }
}

/// What fills a disk is shown for the one with the home folder by a button, and for others by the menu of their row.
/// Without the program for it, nothing is offered.
#[test]
fn what_fills_a_disk_can_be_shown() {
    let disk = |path: &str, explorable: Option<bool>| {
        let mut row = json!({"path": path, "device": path, "kind": "btrfs", "size": 9.0, "used": 5.0, "free": 4.0});
        if let Some(can) = explorable {
            row["explorable"] = json!(can);
        }
        row
    };
    for (can, home, first) in [(Some(true), false, false), (Some(true), true, true), (None, false, false)] {
        let (mut rt, _) = window(Hub::Disks, (560.0, 900.0));
        let mut rows = vec![disk("/", can), disk("/boot", None), disk("/data", can)];
        rows.extend(home.then(|| disk("/home", can)));
        rt.state.metrics.put(Metric::DisksMounted, Reading { rows, ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rt.find("disks.show_usage button").is_some(), can.is_some());
        let mut offers = |path: &str| {
            right_click(&mut rt, &format!("list disks.mounted {path}").replace('/', "∕"));
            let does = can_show(&rt);
            key(&mut rt, Key::Escape);
            settle(&mut rt);
            does
        };
        assert_eq!([offers("/"), offers("/boot"), offers("/data")], [first, false, can.is_some()]);
        if can.is_some() {
            right_click(&mut rt, "list disks.mounted ∕data");
            press(&mut rt, "offer-0");
            assert_eq!(
                asked(&mut rt),
                json!({"op": "actions.run", "key": "disks.show_usage", "value": {"path": "/data"}})
            );
        }
    }
}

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

fn can_show(rt: &Runtime<AppState>) -> bool {
    can(rt).iter().any(|does| does == "Show disk usage")
}

/// A phone can join only the network in use by its code, which the menu of that one shows.
#[test]
fn the_network_in_use_shows_its_code() {
    let mut rt = app(machine(Hub::Network), (1040.0, 3000.0));
    right_click(&mut rt, "list network.wifi_networks Neighbour");
    assert!(!can(&rt).iter().any(|does| does == "Show QR code"));
    let mut rt = app(machine(Hub::Network), (1040.0, 3000.0));
    press(&mut rt, "list network.wifi_networks Home: attic › Show QR code");
    let call = asked(&mut rt);
    assert_eq!(call["key"], "network.wifi_share", "{call}");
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

/// The menu of a card does what a press on it and its cross do. What is in use can't be applied again.
#[test]
fn a_card_has_a_menu_too() {
    let mut s = machine(Hub::Appearance);
    let row = |i: usize| json!({"slug": format!("t{i}"), "name": format!("Theme {i}"), "dark": true, "own": i == 2});
    s.metrics.put(Metric::AppearanceThemes, Reading { rows: (0..3).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("t0".into())));
    let mut rt = app(s, (1040.0, 900.0));
    let clipboard = memory();
    rt.use_clipboard(&clipboard);

    right_click(&mut rt, "theme-t0");
    assert_eq!(can(&rt), ["Copy name"]);
    press(&mut rt, "offer-1");
    assert_eq!(held(&clipboard), "Theme 0");
    right_click(&mut rt, "theme-t1");
    assert_eq!(can(&rt), ["Apply", "Copy name"]);
    press(&mut rt, "offer-0");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.theme", "value": "t1"}));
    right_click(&mut rt, "theme-t2");
    assert_eq!(can(&rt), ["Apply", "Copy name", "Remove"]);
    press(&mut rt, "offer-2");
    assert!(texts(&rt).contains(&"Remove the theme Theme 2?".into()), "{:?}", texts(&rt));
}

//! The menus of rows, cards, sliders and pages.

use super::{can, held, offered, right_click, window};
use crate::{app, asked, key, machine, plain, press, put_changes, reading, rect_of, settle, single, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::clipboard::memory;
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Return belongs to the open menu, and not to the button that has the keyboard below it.
#[test]
fn the_menu_of_an_entry_has_the_keyboard() {
    let (mut rt, clipboard) = window(Hub::Services, (1040.0, 1400.0));
    let row = json!({"name": "web", "title": "web", "about": "Serves pages", "state": "active", "running": true, "failed": false,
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
            crate::key(&mut rt, Key::Tab);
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
            crate::key(&mut rt, Key::Down);
        }
        crate::key(&mut rt, Key::Down);
        crate::key(&mut rt, Key::Enter);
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
        let starred = |rt: &Runtime<AppState>, hub| rt.state.is_starred(hub);
        let told = |rt: &Runtime<AppState>| {
            let all = rt.state.toasts.all.iter().map(|toast| (toast.hub, toast.text.clone(), toast.until.is_some()));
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
        rt.state.toasts.all.clear();
        right_click(&mut rt, "nav-network");
        let menu = rect_of(&rt, "/edit-menu");
        let (name, keys) = (rect_of(&rt, "/offer-0/name"), rect_of(&rt, "/offer-0/shortcut"));
        assert!(name[0] + name[2] + 8.0 <= keys[0] && keys[0] + keys[2] <= menu[0] + menu[2], "{menu:?} {keys:?}");
        press(&mut rt, "offer-0");
        assert!(starred(&rt, Hub::Network) && told(&rt).is_empty() && rt.state.page.told_star, "it is heard");
    }
    let (mut rt, _) = window(Hub::Network, (1040.0, 900.0));
    rt.wheel(100.0, 400.0, 4000.0);
    settle(&mut rt);
    for of in ["nav-home", "nav-favorites"] {
        right_click(&mut rt, of);
        assert!(can(&rt).is_empty() && rt.state.active_hub == Hub::Network);
    }
}

/// What was done to the favorites from the sidebar is undone in the notification that tells of it.
#[test]
fn a_page_starred_by_mistake_is_put_back() {
    let (mut rt, _) = window(Hub::Network, (1040.0, 900.0));
    settle(&mut rt);
    [Hub::Sound, Hub::Bluetooth, Hub::Bar].into_iter().for_each(|hub| rt.state.toggle_favorite(hub));
    let all = |rt: &Runtime<AppState>| rt.state.starred();
    let before = all(&rt);
    let slugs = before.iter().map(|hub| hub.slug()).collect::<Vec<_>>().join(" ");
    let put_back =
        |rt: &mut Runtime<AppState>| rt.state.metrics.set(Metric::AtmosFavorites, Value::Text(slugs.clone()));
    for (hub, words) in [(Hub::Bluetooth, "Removed from Favorites"), (Hub::Power, "Added to Favorites")] {
        right_click(&mut rt, &format!("nav-{}", hub.slug()));
        press(&mut rt, "offer-0");
        assert_eq!(rt.state.toasts.all[0].text, words);
        assert_ne!(all(&rt), before);
        assert!(rt.find("toast-show").is_none(), "it leads to a page that is in the sidebar");
        let favorites = |id: &str| json!({"id": id, "name": "atmos.favorites", "undo": true});
        put_changes(
            &mut rt.state,
            [json!({"id": "9", "name": "idle.lock", "undo": true}), favorites("8"), favorites("7")],
        );
        rt.state.metrics.unsent.clear();
        press(&mut rt, "toast-undo");
        settle(&mut rt);
        let [asked] = &rt.state.metrics.unsent[..] else { panic!("{:?}", rt.state.metrics.unsent) };
        assert_eq!((&asked["op"], &asked["key"]), (&json!("changes.undo"), &json!("8")));
        assert!(rt.state.toasts.all.is_empty() && rt.state.active_hub == Hub::Network);
        put_back(&mut rt);
    }
    // Undone by a key since, it doesn't undo the one before that as well.
    right_click(&mut rt, "nav-power");
    press(&mut rt, "offer-0");
    let undone = json!({"id": "8", "name": "atmos.favorites", "undone": true, "redo": true});
    put_changes(&mut rt.state, [undone, json!({"id": "7", "name": "atmos.favorites", "undo": true})]);
    rt.state.metrics.unsent.clear();
    press(&mut rt, "toast-undo");
    assert!(rt.state.metrics.unsent.is_empty());
    put_back(&mut rt);
    // Changed by its star since, there is nothing left to undo.
    right_click(&mut rt, "nav-power");
    press(&mut rt, "offer-0");
    rt.state.toggle_favorite(Hub::Power);
    assert!(rt.state.toasts.all.is_empty() && all(&rt) == before);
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
                    crate::key(&mut rt, Key::Tab);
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
            rt.state.metrics.answer(id as u32, Ok(Default::default()));
            set(rt, to);
            to
        };
        set(&mut rt, 10.0);
        rt.state.scroll.to = Some("tweaks.swappiness".into());
        rt.invalidate();
        settle(&mut rt);

        // Wherever on its row.
        right_click(&mut rt, "tweaks.swappiness");
        assert_eq!(can(&rt), ["Type a value", "Reset to default (60)"], "{size:?}");
        press(&mut rt, "offer-1");
        settle(&mut rt);
        assert_eq!(done(&mut rt), 60.0);
        assert!(rt.state.menu.context.is_none());

        // There is nothing to put back then.
        right_click(&mut rt, slider);
        assert_eq!(offered(&rt), [("Type a value".into(), true), ("Reset to default (60)".into(), false)]);
        press(&mut rt, "offer-0");
        settle(&mut rt);
        assert!(rt.state.form.fields["dialog-value"].focused, "it can be typed at once");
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
        assert!(rt.state.menu.context.is_none());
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
    let row = json!({"id": "firefox", "name": "Firefox", "comment": "Browse", "source": "", "icon": "", "at_login": false, "command": ""});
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
    assert!(rt.state.menu.context.is_none());
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "apps.open", "value": {"id": "firefox"}}));

    let mut rt = app(machine(Hub::Services), (1040.0, 3000.0));
    let stop = rt.elements().into_iter().find(|e| e.label.as_deref().is_some_and(|label| label.starts_with("Stop: ")));
    let key = stop.unwrap().key.unwrap().clone();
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
        let app = json!({"id": "firefox", "name": "Firefox", "comment": "Browse", "source": "", "icon": "", "at_login": false, "command": "", "removes": "package"});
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
        assert!(rt.state.menu.context.is_none());

        // By keyboard, also from a question that is answered with no.
        let focused = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(focused(&rt).as_deref(), Some(more));
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(offered(&rt), all);
        let at = all.iter().position(|(does, _)| does == "Add shortcut").unwrap();
        press(&mut rt, &format!("offer-{at}"));
        assert!(matches!(rt.state.overlay, Some(Overlay::Dialog(_))) && rt.state.menu.context.is_none());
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

/// What fills a disk is shown for the one with the home folder by a button, and for others by the menu of their row.
/// Without the program for it, nothing is offered.
#[test]
fn what_fills_a_disk_can_be_shown() {
    let disk = |path: &str, explorable: Option<bool>| {
        let mut row = json!({"path": path, "title": path, "device": path, "kind": "btrfs", "size": 9.0, "used": 5.0, "free": 4.0, "full": false});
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

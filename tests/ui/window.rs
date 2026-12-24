//! The window itself: the sidebar, the bar at the top, favorites, and the way back.

use rune::{Key, KeyEvent, Mods, PointerButton, Runtime};
use serde_json::json;

use super::{announced, app, asked, key, machine, press, reading, rect_of, settle, spoken, text_size, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::{Call, Span};
use atmos::{AppState, Hub};

#[test]
fn every_page_opens_from_the_sidebar() {
    let mut rt = app(AppState::default(), (1040.0, 2000.0));
    for &hub in Hub::ALL {
        press(&mut rt, &format!("nav-{}", hub.slug()));
        assert_eq!(rt.state.active_hub, hub);
    }
}

#[test]
fn favorites_are_pinned_with_the_star() {
    let mut rt = app(AppState { active_hub: Hub::Sound, ..AppState::default() }, (1040.0, 900.0));
    press(&mut rt, "favorite");
    press(&mut rt, "nav-favorites");
    press(&mut rt, "open-sound");
    assert_eq!(rt.state.active_hub, Hub::Sound);
}

/// Ctrl+D does what the star does, wherever the focus is, and says so to whoever can't see the star.
#[test]
fn a_page_is_made_a_favorite_from_the_keyboard() {
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let starred = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('d'), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
        settle(rt);
        (rt.state.prefs.favorites().collect::<Vec<_>>(), announced(rt).join(" "))
    };
    assert_eq!(starred(&mut rt), (vec![Hub::Sound], "Added to Favorites".into()));
    assert_eq!(starred(&mut rt), (vec![], "Removed from Favorites".into()));
    press(&mut rt, "nav-displays");
    assert_eq!(announced(&rt).join(" "), "", "that was about another page");
    assert_eq!(starred(&mut rt).0, [Hub::Displays]);
    // Home and Favorites list them, and can't be one.
    press(&mut rt, "nav-home");
    assert_eq!(starred(&mut rt), (vec![Hub::Displays], String::new()));
    // The star tells its shortcut.
    press(&mut rt, "nav-sound");
    let [x, y, ..] = rect_of(&rt, "/favorite");
    rt.pointer_move(x + 10.0, y + 10.0);
    settle(&mut rt);
    let tip: Vec<_> = rt.elements().into_iter().filter(|e| e.path.contains("/tip/")).filter_map(|e| e.text).collect();
    assert_eq!(tip, ["Add to Favorites", "Ctrl", "D"]);
}

#[test]
fn slugs_lead_to_pages() {
    assert_eq!(Hub::from_slug("home"), Some(Hub::Home));
    assert_eq!(Hub::from_slug("network/wifi"), Some(Hub::Network));
    assert_eq!(Hub::from_slug("unknown-hub"), None);
}

/// Somebody who comes back from a terminal sees what they did there.
#[test]
fn coming_back_to_the_window_reads_again() {
    let mut rt = app(machine(Hub::Security), (1040.0, 900.0));
    rt.window_focus(true);
    settle(&mut rt);
    rt.state.metrics.unsent.clear();
    rt.window_focus(false);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty(), "leaving asks for nothing");
    rt.window_focus(true);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "metrics.refresh"}));
}

/// Icons without a name beside them tell it in a tooltip, which covers none of the others.
#[test]
fn an_icon_tells_its_name() {
    let rect = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
    let shown = |rt: &Runtime<AppState>, name: &str| {
        rect(rt, "/tip").is_some()
            && rt.elements().iter().any(|e| e.path.contains("/tip/") && e.text.as_deref() == Some(name))
    };
    for size in [12.0, 16.0] {
        let mut s = machine(Hub::Home);
        text_size(&mut s, size);
        let mut rt = app(s, (700.0, 900.0));
        let icon = rect(&rt, "/nav-displays").unwrap();
        rt.pointer_move(icon[0] + 10.0, icon[1] + 10.0);
        settle(&mut rt);
        assert!(shown(&rt, "Displays"), "{size}");
        let [x, y, _, h] = rect(&rt, "/tip").unwrap();
        assert!(x >= icon[0] + icon[2], "{size}: it lies over the icons");
        assert!((y + h / 2.0 - icon[1] - icon[3] / 2.0).abs() < 1.0, "{size}: it isn't beside its icon");
        // The next one takes over, and choosing it is enough of an answer.
        let next = rect(&rt, "/nav-windows").unwrap();
        rt.pointer_move(next[0] + 10.0, next[1] + 10.0);
        settle(&mut rt);
        assert!(shown(&rt, "Windows") && !shown(&rt, "Displays"));
        press(&mut rt, "nav-windows");
        settle(&mut rt);
        assert!(rt.state.active_hub == Hub::Windows && rect(&rt, "/tip").is_none());
    }
    // With its name in sight an item needs none, and one that can be guessed takes a moment.
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let item = rect(&rt, "/nav-displays").unwrap();
    rt.pointer_move(item[0] + 10.0, item[1] + 10.0);
    settle(&mut rt);
    assert!(rect(&rt, "/tip").is_none());
    let star = rect(&rt, "/favorite").unwrap();
    rt.pointer_move(star[0] + 10.0, star[1] + 10.0);
    settle(&mut rt);
    assert!(shown(&rt, "Add to Favorites"));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(rect(&rt, "/tip").is_none());
}

/// Without favorites, their page says how to get some, in its middle, and lists the first at once.
#[test]
fn a_page_without_favorites_says_how_to_get_some() {
    for (window, size) in [((1040.0, 720.0), 12.0), ((560.0, 420.0), 20.0)] {
        let mut s = machine(Hub::Favorites);
        text_size(&mut s, size);
        let mut rt = app(s, window);
        let card = rect_of(&rt, "/nothing-yet");
        for part in ["badge", "words/title", "words/how"] {
            let [x, y, w, h] = rect_of(&rt, &format!("/nothing-yet/empty/{part}"));
            assert!((x + w / 2.0 - card[0] - card[2] / 2.0).abs() < 1.0, "{window:?}: {part} is off the middle");
            assert!(y > card[1] && y + h < card[1] + card[3], "{window:?}: {part}");
        }
        // The symbol fills its square as the ones of lists do.
        let [glyph, square] =
            ["badge/glyph", "badge"].map(|part| rect_of(&rt, &format!("/nothing-yet/empty/{part}"))[2]);
        assert!((0.55..0.65).contains(&(glyph / square)), "{window:?}: {glyph} in {square}");
        assert!(texts(&rt).contains(&"No favorites yet".into()));
        press(&mut rt, "nav-monitor");
        press(&mut rt, "favorite");
        press(&mut rt, "nav-favorites");
        // It can't be one itself, nor can Home, which lists them too.
        assert!(rt.find("favorite").is_none(), "{window:?}");
        assert!(rt.find("nothing-yet").is_none() && rt.find("open-monitor").is_some(), "{window:?}");
    }
}

/// The window is called after the page that is open, however it was come to.
#[test]
fn the_window_is_called_after_its_page() {
    let mut rt = app(machine(Hub::Sound), (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let title = |rt: &mut Runtime<AppState>| {
        settle(rt);
        rt.accessibility_json().to_string()
    };
    assert!(title(&mut rt).contains("Sound – Atmos"), "{}", &title(&mut rt)[..400]);
    press(&mut rt, "nav-displays");
    assert!(title(&mut rt).contains("Displays – Atmos"));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    assert!(title(&mut rt).contains("Sound – Atmos"));
}

/// A favorite can be taken off in the list, too. It stays there until the page is left, so that it
/// can be put back where it was.
#[test]
fn a_favorite_is_taken_off_in_the_list() {
    let mut s = machine(Hub::Home);
    [Hub::Sound, Hub::Bar, Hub::Input].into_iter().for_each(|hub| s.toggle_favorite(hub));
    s.open(Hub::Favorites);
    let mut rt = app(s, (560.0, 720.0));
    let kept = |rt: &Runtime<AppState>| rt.state.prefs.favorites().collect::<Vec<_>>();
    let label = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/star-sound")).and_then(|e| e.label).unwrap()
    };
    let places = |rt: &Runtime<AppState>| ["sound", "bar", "input"].map(|of| rect_of(rt, &format!("/open-{of}")));
    let before = places(&rt);
    // The star is beside the link, not on it.
    let star = rect_of(&rt, "/star-sound");
    assert!(before[0][0] + before[0][2] <= star[0] + 0.5);

    assert_eq!(label(&rt), "Remove from Favorites: Sound");
    press(&mut rt, "star-sound");
    assert_eq!((rt.state.active_hub, kept(&rt)), (Hub::Favorites, vec![Hub::Bar, Hub::Input]));
    assert_eq!((label(&rt).as_str(), places(&rt)), ("Add to Favorites: Sound", before));
    press(&mut rt, "star-sound");
    assert_eq!(kept(&rt), [Hub::Sound, Hub::Bar, Hub::Input]);

    press(&mut rt, "star-sound");
    press(&mut rt, "open-bar");
    assert_eq!(rt.state.active_hub, Hub::Bar);
    rt.state.open(Hub::Favorites);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("open-sound").is_none() && rt.find("open-input").is_some());
}

/// Favorites are put in order in the menu of each, or with Alt and an arrow, on their page and on Home. The
/// keyboard stays on the one that moves. One that was just taken off keeps its place among them.
#[test]
fn favorites_have_an_order() {
    for (hub, width) in [(Hub::Favorites, 1040.0), (Hub::Home, 560.0)] {
        let mut s = machine(hub);
        [Hub::Sound, Hub::Bar, Hub::Input].into_iter().for_each(|hub| s.toggle_favorite(hub));
        let mut rt = app(s, (width, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let kept = |rt: &Runtime<AppState>| {
            let mut seen = ["sound", "bar", "input"].map(|of| (rect_of(rt, &format!("/open-{of}"))[1], of));
            seen.sort_by(|a, b| a.0.total_cmp(&b.0));
            let saved: Vec<_> = rt.state.prefs.favorites().map(Hub::slug).collect();
            (seen.map(|(_, of)| of), saved)
        };
        let choose = |rt: &mut Runtime<AppState>, of: &str, does: &str| {
            let (x, y) = rt.find(&format!("open-{of}")).unwrap();
            rt.secondary_down(x, y);
            rt.secondary_up(x, y);
            settle(rt);
            let item = rt.elements().into_iter().find(|e| e.label.as_deref() == Some(does) && e.role == "menuitem");
            let (item, faint) = item.map(|e| (e.key.unwrap(), e.opacity < 0.9)).unwrap();
            if faint {
                key(rt, Key::Escape);
                settle(rt);
                return false;
            }
            press(rt, &item);
            settle(rt);
            true
        };
        assert!(!choose(&mut rt, "sound", "Move up") && !choose(&mut rt, "input", "Move down"));
        assert!(choose(&mut rt, "input", "Move up"));
        assert_eq!(kept(&rt), (["sound", "input", "bar"], vec!["sound", "input", "bar"]), "{hub:?}");
        assert!(choose(&mut rt, "sound", "Move down"));
        assert_eq!(kept(&rt), (["input", "sound", "bar"], vec!["input", "sound", "bar"]));
        assert_eq!(rt.state.active_hub, hub);

        for _ in 0..90 {
            if rt.elements().iter().any(|e| e.focused && e.key.as_deref() == Some("open-sound")) {
                break;
            }
            key(&mut rt, Key::Tab);
        }
        // Once more than there is room for.
        for _ in 0..2 {
            rt.key(KeyEvent { key: Key::Down, mods: Mods { alt: true, ..Mods::default() } });
            settle(&mut rt);
        }
        assert_eq!(kept(&rt), (["input", "bar", "sound"], vec!["input", "bar", "sound"]));
        assert!(rt.elements().iter().any(|e| e.focused && e.key.as_deref() == Some("open-sound")), "{hub:?}");
        assert!(rt.accessibility_json().to_string().contains("Sound, 3 of 3"));

        if hub == Hub::Favorites {
            assert!(choose(&mut rt, "bar", "Remove from Favorites"));
            assert!(choose(&mut rt, "sound", "Move up"));
            assert_eq!(kept(&rt), (["input", "sound", "bar"], vec!["input", "sound"]));
            assert!(choose(&mut rt, "bar", "Add to Favorites"));
            assert_eq!(kept(&rt).1, ["input", "sound", "bar"]);
            assert!(rt.state.toasts.is_empty(), "the stars of the list show it");

            // From the sidebar, too.
            let (x, y) = rt.find("nav-monitor").unwrap();
            rt.secondary_down(x, y);
            rt.secondary_up(x, y);
            settle(&mut rt);
            press(&mut rt, "offer-0");
            settle(&mut rt);
            assert!(rect_of(&rt, "/open-monitor")[1] > rect_of(&rt, "/open-bar")[1]);
        }
    }
}

/// A favorite is dragged to its place by its icon. It follows the pointer, the others make room, and letting it go opens
/// nothing. Escape puts it back, and a press still opens its page.
#[test]
fn a_favorite_is_dragged_to_its_place() {
    for (hub, width) in [(Hub::Favorites, 1040.0), (Hub::Home, 1040.0), (Hub::Favorites, 560.0)] {
        let mut s = machine(hub);
        [Hub::Sound, Hub::Bar, Hub::Input].into_iter().for_each(|hub| s.toggle_favorite(hub));
        let mut rt = app(s, (width, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let saved = |rt: &Runtime<AppState>| rt.state.prefs.favorites().map(Hub::slug).collect::<Vec<_>>();
        let y = |rt: &Runtime<AppState>, of: &str| rect_of(rt, &format!("/open-{of}"))[1];
        let places = ["sound", "bar", "input"].map(|of| y(&rt, of));
        let (x, from) = rt.find("handle-sound").unwrap();
        let drag = |rt: &mut Runtime<AppState>, by: f32| {
            rt.pointer_move(x, from);
            rt.pointer_down(x, from);
            for step in 1..=10 {
                rt.pointer_move(x, from + by * step as f32 / 10.0);
                rt.frame(1.0 / 60.0);
            }
        };

        drag(&mut rt, 70.0);
        assert!((y(&rt, "sound") - places[0] - 70.0).abs() < 1.0, "{hub:?}: it isn't where the pointer is");
        settle(&mut rt);
        assert!((y(&rt, "bar") - places[0]).abs() < 1.0 && y(&rt, "input") == places[2], "{hub:?}");
        assert_eq!(saved(&rt), ["sound", "bar", "input"], "not before it is let go");
        rt.pointer_up(x, from + 70.0);
        settle(&mut rt);
        assert_eq!((rt.state.active_hub, saved(&rt)), (hub, vec!["bar", "sound", "input"]));
        assert_eq!(["bar", "sound", "input"].map(|of| y(&rt, of)), places, "{hub:?}");

        // The first of them is another now.
        drag(&mut rt, 400.0);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        rt.pointer_up(x, from + 400.0);
        settle(&mut rt);
        assert_eq!((rt.state.active_hub, saved(&rt)), (hub, vec!["bar", "sound", "input"]), "Escape");
        assert_eq!(["bar", "sound", "input"].map(|of| y(&rt, of)), places, "{hub:?}: Escape");

        drag(&mut rt, 2.0);
        rt.pointer_up(x, from + 2.0);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, Hub::Bar, "a hand is never quite still");
    }
}

/// Held at the edge of the window, a favorite scrolls the page to the places that are out of sight, and stays
/// under the pointer. That ends with the last place, and with letting go. The wheel scrolls under it, too.
#[test]
fn a_dragged_favorite_scrolls_the_page() {
    let all: Vec<_> = Hub::ALL.iter().copied().filter(|&hub| atmos::prefs::Prefs::can_be_favorite(hub)).collect();
    for (hub, size) in [(Hub::Favorites, (1040.0, 700.0)), (Hub::Home, (1040.0, 700.0)), (Hub::Home, (560.0, 420.0))] {
        let mut s = machine(hub);
        all.iter().for_each(|&hub| s.toggle_favorite(hub));
        let mut rt = app(s, size);
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let middle = |rt: &Runtime<AppState>, of: &str| {
            let [_, y, _, h] = rect_of(rt, &format!("/open-{of}"));
            y + h / 2.0
        };
        let frames = |rt: &mut Runtime<AppState>, count: usize| (0..count).for_each(|_| _ = rt.frame(1.0 / 60.0));
        let place = |rt: &Runtime<AppState>, of: Hub| rt.state.prefs.favorites().position(|hub| hub == of).unwrap();
        let scrolled = |rt: &Runtime<AppState>| rt.state.scrolled.get()[0];

        // To the end from the first that can be seen.
        let down = middle(&rt, all[3].slug()) - 150.0;
        rt.wheel(size.0 * 0.6, size.1 / 2.0, -down);
        settle(&mut rt);
        let seen = |rt: &Runtime<AppState>, of: &Hub| (120.0..size.1 - 60.0).contains(&middle(rt, of.slug()));
        let taken = *all.iter().find(|of| seen(&rt, of)).unwrap();
        let (x, from) = rt.find(&format!("handle-{}", taken.slug())).unwrap();
        let last = all.len() - 1;
        rt.pointer_move(x, from);
        rt.pointer_down(x, from);
        frames(&mut rt, 30);
        let still = scrolled(&rt);
        rt.pointer_move(x, from + 10.0);
        frames(&mut rt, 2);
        assert_eq!(scrolled(&rt), still, "{hub:?}: not in the middle of the window");
        rt.pointer_move(x, size.1 - 6.0);
        frames(&mut rt, 3);
        let mut before = scrolled(&rt);
        for _ in 0..40 {
            frames(&mut rt, 1);
            let now = scrolled(&rt);
            assert!(now > before && now - before <= 16.0, "{hub:?}: {now} after {before}");
            let off = middle(&rt, taken.slug()) - (size.1 - 6.0);
            assert!(off.abs() < 1.5, "{hub:?}: {off} from the pointer");
            before = now;
        }
        frames(&mut rt, 600);
        let end = scrolled(&rt);
        frames(&mut rt, 30);
        assert_eq!(scrolled(&rt), end, "{hub:?}");
        assert!(rect_of(&rt, &format!("/open-{}", taken.slug()))[1] + 56.0 <= size.1, "{hub:?}: it can be seen");
        rt.pointer_up(x, size.1 - 6.0);
        settle(&mut rt);
        assert_eq!((place(&rt, taken), rt.state.active_hub), (last, hub));
        assert!((scrolled(&rt) - end).abs() < 1.0, "{hub:?}: letting go moves nothing");

        // And back to the start. Escape leaves it where it was.
        for escapes in [true, false] {
            let (x, from) = rt.find(&format!("handle-{}", taken.slug())).unwrap();
            rt.pointer_move(x, from);
            rt.pointer_down(x, from);
            rt.pointer_move(x, from - 10.0);
            rt.pointer_move(x, 60.0);
            frames(&mut rt, 900);
            if escapes {
                key(&mut rt, Key::Escape);
            }
            rt.pointer_up(x, 60.0);
            settle(&mut rt);
            assert_eq!(place(&rt, taken), if escapes { last } else { 0 }, "{hub:?}");
            rt.wheel(size.0 * 0.6, size.1 / 2.0, -9000.0);
            settle(&mut rt);
        }
        assert_eq!(rt.state.active_hub, hub);

        // Under the wheel it stays with the pointer.
        let (x, from) = rt.find(&format!("handle-{}", all[last].slug())).unwrap();
        rt.pointer_move(x, from);
        rt.pointer_down(x, from);
        rt.pointer_move(x, 220.0);
        frames(&mut rt, 5);
        let before = scrolled(&rt);
        rt.wheel(x, 220.0, 120.0);
        settle(&mut rt);
        assert!(scrolled(&rt) < before - 60.0, "{hub:?}");
        let off = middle(&rt, all[last].slug()) - 220.0;
        assert!(off.abs() < 1.5, "{hub:?}: {off} from the pointer after the wheel");
        rt.pointer_up(x, 220.0);
        settle(&mut rt);
    }
}

/// A finger on a favorite scrolls the page, as anywhere else. Only on its icon it moves the favorite.
#[test]
fn a_finger_scrolls_over_the_favorites() {
    use rune::TouchPhase::{Ended, Moved, Started};
    let mut s = machine(Hub::Favorites);
    let all: Vec<_> = Hub::ALL.iter().copied().filter(|&hub| atmos::prefs::Prefs::can_be_favorite(hub)).collect();
    all.iter().for_each(|&hub| s.toggle_favorite(hub));
    let mut rt = app(s, (1040.0, 700.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    for (on, moves) in [("open", false), ("handle", true)] {
        let (x, y) = rt.find(&format!("{on}-{}", all[5].slug())).unwrap();
        rt.touch(1, Started, x, y, 0.0);
        for step in 1..=10 {
            rt.touch(1, Moved, x, y - 13.0 * step as f32, f64::from(step) * 0.02);
            rt.frame(1.0 / 60.0);
        }
        rt.touch(1, Ended, x, y - 130.0, 0.5);
        settle(&mut rt);
        let at = rt.state.prefs.favorites().position(|hub| hub == all[5]);
        assert_eq!((at, rt.state.active_hub), (Some(if moves { 3 } else { 5 }), Hub::Favorites), "{on}");
        assert!(rt.state.scrolled.get()[0] > 100.0, "{on}: {:?}", rt.state.scrolled.get());
    }
}

/// For Tab the sidebar is one stop, at the open page. From there the arrows open the others, and the
/// focus goes with them. However many they pass, going back is one step.
#[test]
fn the_sidebar_is_one_stop() {
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        let on = |rt: &Runtime<AppState>| {
            rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default()
        };
        let mut go = |key: Key, alt: bool, shift: bool| {
            rt.key(KeyEvent { key, mods: Mods { alt, shift, ..Mods::default() } });
            settle(&mut rt);
            (rt.state.active_hub, on(&rt), rt.state.behind.len())
        };
        go(Key::Tab, false, false);
        assert_eq!(go(Key::Tab, false, false), (Hub::Sound, "nav-sound".into(), 0));
        // In a narrow window it is always folded, and has no button for that.
        assert_eq!(go(Key::Tab, false, false).1, if width < 760.0 { "page-menu" } else { "fold-sidebar" });
        assert_eq!(go(Key::Tab, false, true).1, "nav-sound");

        let at = Hub::ALL.iter().position(|&hub| hub == Hub::Sound).unwrap();
        for step in 1..=3 {
            let to = Hub::ALL[at + step];
            assert_eq!(go(Key::Down, false, false), (to, format!("nav-{}", to.slug()), 1));
        }
        assert_eq!(go(Key::Down, true, false), (Hub::ALL[at + 3], format!("nav-{}", Hub::ALL[at + 3].slug()), 1));
        assert_eq!(go(Key::Up, false, false).0, Hub::ALL[at + 2]);
        assert_eq!(go(Key::Home, false, false), (Hub::ALL[0], format!("nav-{}", Hub::ALL[0].slug()), 1));
        assert_eq!((go(Key::Left, true, false).0, go(Key::Right, true, false).0), (Hub::Sound, Hub::ALL[0]), "{width}");
    }
}

/// Every way to step through the pages goes on from the last to the first, and back.
#[test]
fn the_pages_go_round() {
    let (first, last) = (Hub::ALL[0], Hub::ALL[Hub::ALL.len() - 1]);
    for in_sidebar in [false, true] {
        let keys: &[(Key, Key)] = if in_sidebar {
            &[(Key::Down, Key::Up), (Key::Right, Key::Left), (Key::Command('j'), Key::Command('k'))]
        } else {
            &[(Key::Command('j'), Key::Command('k'))]
        };
        for (next, before) in keys {
            let mut rt = app(machine(last), (1040.0, 720.0));
            rt.on_key = Some(atmos::ui::on_key);
            if in_sidebar {
                (0..2).for_each(|_| key(&mut rt, Key::Tab));
                assert!(rt.elements().iter().any(|e| e.focused && e.path.ends_with(&format!("/nav-{}", last.slug()))));
            }
            for (way, to) in [(next, first), (next, Hub::ALL[1]), (before, first), (before, last)] {
                key(&mut rt, way.clone());
                settle(&mut rt);
                assert_eq!(rt.state.active_hub, to, "{way:?}, in the sidebar {in_sidebar}");
            }
        }
    }
}

/// Whoever follows a link comes back to where they were on the page.
#[test]
fn going_back_leads_to_where_one_was() {
    let alt = |rt: &mut Runtime<AppState>, key: Key| {
        rt.key(KeyEvent { key, mods: Mods { alt: true, ..Mods::default() } });
        settle(rt);
    };
    let at = |rt: &Runtime<AppState>| rt.state.scrolled.get()[0];
    let mut s = machine(Hub::Software);
    let rows: Vec<_> = (0..300)
        .map(|i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"}))
        .collect();
    let packages: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::SoftwarePackages, packages.clone());
    s.shown.insert("list software.packages".into(), usize::MAX);
    let mut rt = app(s, (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    assert!(rt.find("back").is_some(), "it keeps its place");
    alt(&mut rt, Key::Left);
    assert_eq!(rt.state.active_hub, Hub::Software, "there is nothing to go back to");

    rt.wheel(700.0, 400.0, -4000.0);
    settle(&mut rt);
    let was = at(&rt);
    assert!(was > 3000.0, "{was}");
    // The sidebar is at the open page.
    rt.wheel(100.0, 400.0, 4000.0);
    settle(&mut rt);
    press(&mut rt, "nav-sound");
    assert_eq!((rt.state.active_hub, at(&rt)), (Hub::Sound, 0.0));

    // The readings come a moment after the page does.
    press(&mut rt, "back");
    assert_eq!(rt.state.active_hub, Hub::Software);
    rt.state.metrics.put(Metric::SoftwarePackages, packages.clone());
    for metric in atmos::pages::metrics(Hub::Software) {
        if rt.state.metrics.awaits(metric) {
            rt.state.metrics.put(metric, reading(State::Unavailable, []));
        }
    }
    rt.invalidate();
    settle(&mut rt);
    assert!((at(&rt) - was).abs() < 1.0, "{} is not {was}", at(&rt));

    alt(&mut rt, Key::Right);
    assert_eq!(rt.state.active_hub, Hub::Sound);
    // With a slider in focus, too, whose value stays.
    rt.state.metrics.put(Metric::AudioVolume, reading(State::Ok, [(String::new(), 40.0)]));
    rt.invalidate();
    settle(&mut rt);
    let on_slider = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.role == "slider");
    for _ in 0..60 {
        if !on_slider(&rt) {
            key(&mut rt, Key::Tab);
            settle(&mut rt);
        }
    }
    assert!(on_slider(&rt));
    rt.state.metrics.unsent.clear();
    alt(&mut rt, Key::Left);
    assert_eq!(rt.state.active_hub, Hub::Software);
    assert!(rt.state.metrics.unsent.is_empty(), "the slider moved");

    // The buttons at the side of a mouse.
    for (button, hub) in [(PointerButton::Forward, Hub::Sound), (PointerButton::Back, Hub::Software)] {
        rt.button_down(700.0, 300.0, button);
        rt.frame(1.0 / 60.0);
        rt.button_up(700.0, 300.0, button);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, hub);
    }

    for (to, hub) in [("forward", Hub::Sound), ("back", Hub::Software)] {
        // Past every package.
        for _ in 0..900 {
            if !rt.elements().iter().any(|e| e.focused && e.path.ends_with(&format!("/{to}"))) {
                key(&mut rt, Key::Tab);
            }
        }
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, hub, "Enter on {to}");
    }

    // Walking past pages with the keyboard is one way, not many.
    let command = |rt: &mut Runtime<AppState>, c: char| {
        rt.key(KeyEvent { key: Key::Command(c), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
        settle(rt);
    };
    (0..3).for_each(|_| command(&mut rt, 'j'));
    assert_ne!(rt.state.active_hub, Hub::Software);
    alt(&mut rt, Key::Left);
    assert_eq!(rt.state.active_hub, Hub::Software);
}

/// With all that the bar at the top can have in it, there is room for it in the smallest window.
#[test]
fn the_bar_at_the_top_has_room() {
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        let on = s.metrics.flag(Metric::SecurityFirewall).unwrap();
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(!on));
        s.metrics.answer(1_000_001, Ok(String::new()));
        s.metrics.lose(Some("the Atmos service stopped"));
        s.gone = Some((-100.0, true));
        let rt = app(s, (560.0, 700.0));
        assert!(texts(&rt).contains(&"Not connected".into()));
        let (path, tools) = (rect_of(&rt, "/active-hub-label"), rect_of(&rt, "/take-back"));
        assert!(path[0] + path[2] + 16.0 <= tools[0], "{hub:?}: {path:?} and {tools:?}");
    }
}

/// What the bar at the top has on several pages is in the same place on all of them.
#[test]
fn the_bar_at_the_top_stays_as_pages_change() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Home);
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(false));
        s.metrics.answer(1_000_001, Ok(String::new()));
        let mut rt = app(s, (width, 700.0));
        let mut places = std::collections::BTreeMap::new();
        for &hub in Hub::ALL {
            rt.state.open(hub);
            rt.invalidate();
            settle(&mut rt);
            for e in rt.elements().iter().filter(|e| ["/live", "/favorite"].iter().any(|key| e.path.ends_with(key))) {
                let was = *places.entry(e.path.clone()).or_insert(e.rect);
                assert_eq!(e.rect, was, "{hub:?} moves {}", e.path);
            }
        }
        assert_eq!(places.len(), 2, "{places:?}");
    }
}

/// The sidebar is one list of pages in named groups, folded or not, and says which page is open.
#[test]
fn the_sidebar_says_what_it_is() {
    for width in [560.0, 1040.0] {
        let rt = app(machine(Hub::Sound), (width, 2000.0));
        let all = spoken(&rt);
        let list = all.iter().map(|(node, _)| node).find(|n| n["key"] == "nav").unwrap();
        assert_eq!((list["role"].as_str(), list["name"].as_str()), (Some("tab-list"), Some("Pages")));
        let groups = list["children"].as_array().unwrap();
        let names: Vec<_> = groups.iter().filter_map(|group| group["name"].as_str()).collect();
        assert_eq!(names, ["Overview", "Desktop", "Input", "Devices", "Apps", "Admin"]);
        let tabs: Vec<_> = groups.iter().flat_map(|group| group["children"].as_array().unwrap()).collect();
        assert_eq!(tabs.len(), Hub::ALL.len(), "there is more in it than pages");
        for tab in tabs {
            let open = tab["states"].as_array().into_iter().flatten().any(|state| state == "selected");
            assert_eq!(open, tab["key"] == "nav-sound", "{tab}");
        }
    }
}

/// The sidebar starts at its top, also after a search, and scrolls only for a page that couldn't be seen there.
#[test]
fn the_sidebar_scrolls_no_further_than_it_must() {
    for (hub, moves) in [(Hub::Home, false), (Hub::Sound, false), (Hub::Security, true)] {
        let mut rt = app(machine(hub), (1040.0, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        for when in ["at the start", "after a search"] {
            (0..2).for_each(|_| settle(&mut rt));
            let from_top = |of: &str| rect_of(&rt, of)[1] - rect_of(&rt, "/nav-scroll")[1];
            assert_eq!(from_top("/nav-home") < 0.0, moves, "{hub:?} {when}: {}", from_top("/nav-home"));
            // Some of those after it are seen as well.
            let [_, y, _, h] = rect_of(&rt, "/nav-scroll");
            let [_, open, _, _] = rect_of(&rt, &format!("/nav-{}", hub.slug()));
            assert!(open < y + h - 60.0, "{hub:?} {when}: {open} of {h}");
            key(&mut rt, Key::Text("/".into()));
            settle(&mut rt);
            write(&mut rt, "volume");
            settle(&mut rt);
            (0..2).for_each(|_| {
                key(&mut rt, Key::Escape);
                settle(&mut rt);
            });
        }
    }
}

/// The sidebar shows which page is open: at the start, after a search, and when it folds.
#[test]
fn the_open_page_is_in_view_in_the_sidebar() {
    let hub = Hub::Security;
    let seen = |rt: &mut Runtime<AppState>, when: &str| {
        settle(rt);
        settle(rt);
        let all = rt.elements();
        let of = |end: &str| all.iter().find(|e| e.path.ends_with(end) && !e.exiting).unwrap().rect;
        let (list, item) = (of("/nav-scroll"), of("/nav-security"));
        // Clear of the fade at its edges, too.
        let (from, to) = (list[1] + 12.0, list[1] + list[3] - 12.0);
        assert!(item[1] >= from && item[1] + item[3] <= to, "{when}: {item:?} in {list:?}");
    };
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(hub), (width, 500.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        seen(&mut rt, &format!("{width}: at the start"));
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "volume");
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        assert!(!rt.state.searching());
        seen(&mut rt, &format!("{width}: after a search"));
        rt.set_viewport((1600.0 - width, 500.0), 1.0);
        seen(&mut rt, &format!("{width}: folded or not"));
    }
}

/// The desktop gives a window another height whenever others open or close. The sidebar goes on showing the open page,
/// as if the window had opened like that, unless somebody has scrolled it.
#[test]
fn the_open_page_stays_in_view_when_the_window_gets_lower() {
    let open = |hub: Hub| {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        (0..3).for_each(|_| settle(&mut rt));
        rt
    };
    let to = |rt: &mut Runtime<AppState>, height: f32| {
        rt.set_viewport((1040.0, height), 1.0);
        (0..3).for_each(|_| settle(rt));
    };
    for hub in [Hub::Home, Hub::Power, Hub::Hooks, Hub::System, Hub::Changes] {
        let row = format!("/nav-{}", hub.slug());
        let mut rt = open(hub);
        let before = rect_of(&rt, &row);
        for height in [600.0, 420.0, 1300.0] {
            to(&mut rt, height);
            let [_, y, _, h] = rect_of(&rt, &row);
            let [_, top, ..] = rect_of(&rt, "/nav-scroll");
            assert!(y >= top && y + h + 12.0 <= height, "{hub:?} at {height}: {y}");
        }
        to(&mut rt, 900.0);
        assert_eq!(rect_of(&rt, &row), before, "{hub:?}");
    }

    // Scrolled a little, the list stays where it is as long as the page is seen.
    let mut rt = open(Hub::System);
    let place = |rt: &Runtime<AppState>| rect_of(rt, "/nav-system")[1];
    let before = place(&rt);
    rt.wheel(100.0, 400.0, -60.0);
    settle(&mut rt);
    let scrolled = place(&rt);
    assert_eq!(scrolled, before - 60.0);
    to(&mut rt, 860.0);
    assert_eq!(place(&rt), scrolled);
    to(&mut rt, 600.0);
    assert!(place(&rt) < 560.0, "{}", place(&rt));
    // Scrolled away from it, nothing brings it back.
    rt.wheel(100.0, 400.0, 2000.0);
    settle(&mut rt);
    let away = place(&rt);
    assert!(away > 900.0, "{away}");
    to(&mut rt, 500.0);
    assert_eq!(place(&rt), away);
}

/// What is being used is still there when the desktop gives the window another size: the button under its menu, and the
/// result that Return opens. A menu of the right button would no longer be at what it is for.
#[test]
fn what_is_used_stays_in_view_when_the_window_gets_smaller() {
    let open = |hub: Hub| {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let to = |rt: &mut Runtime<AppState>, size: (f32, f32)| {
        rt.set_viewport(size, 1.0);
        (0..3).for_each(|_| settle(rt));
    };
    let small = [(1040.0, 500.0), (560.0, 420.0)];

    let mut rt = open(Hub::System);
    press(&mut rt, "system.timezone-trigger");
    settle(&mut rt);
    for size in small {
        to(&mut rt, size);
        assert!(rt.state.overlay.is_some());
        let [_, y, _, h] = rect_of(&rt, "/system.timezone-trigger");
        assert!(y >= 46.0 && y + h <= size.1, "the button is at {y} of {size:?}");
    }

    let mut rt = open(Hub::Home);
    key(&mut rt, Key::Text("/".into()));
    settle(&mut rt);
    write(&mut rt, "s");
    settle(&mut rt);
    for _ in 0..11 {
        key(&mut rt, Key::Down);
        settle(&mut rt);
    }
    let found = rt.state.found();
    let row = format!("/{}", found[rt.state.highlighted(&found)].row());
    assert!(rect_of(&rt, &row)[1] > 420.0, "it would be out of sight");
    for size in small {
        to(&mut rt, size);
        let [_, y, _, h] = rect_of(&rt, &row);
        assert!(y >= 46.0 && y + h <= size.1, "the result is at {y} of {size:?}");
    }

    let mut rt = open(Hub::System);
    let [x, y, w, h] = rect_of(&rt, "/nav-tweaks");
    rt.secondary_down(x + w / 2.0, y + h / 2.0);
    rt.secondary_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(rt.state.context.is_some());
    to(&mut rt, small[0]);
    assert!(rt.state.context.is_none());
}

/// The sidebar tells on every page how much needs attention, and nothing while nothing does.
#[test]
fn the_sidebar_counts_what_needs_attention() {
    let open = |names: &[&str], width: f32| {
        let mut s = machine(Hub::Sound);
        let rows = names.iter().map(|name| json!({"name": name, "reason": "it broke"})).collect();
        s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
        app(s, (width, 900.0))
    };
    let badge = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.into_iter().filter(|e| e.path.contains("nav-sentinel/trouble")).collect::<Vec<_>>()
    };
    let told = |rt: &Runtime<AppState>| {
        let (node, _) = spoken(rt).into_iter().find(|(node, _)| node["name"] == "Sentinel").unwrap();
        node["description"].as_str().unwrap_or_default().to_string()
    };
    // One of them is about a setting of the open page, which says so itself.
    let rt = open(&["disk sda", "services.user a.service", "audio.volume"], 1040.0);
    assert!(badge(&rt).iter().any(|e| e.text.as_deref() == Some("2")));
    assert_eq!(told(&rt), "2 things need attention");
    let (row, count) = (rect_of(&rt, "nav-sentinel"), rect_of(&rt, "nav-sentinel/trouble/count"));
    assert!((row[0] + row[2] - count[0] - count[2] - 8.0).abs() < 1.0, "{row:?} {count:?}");
    // Folded there is room for a dot.
    let mut rt = open(&["Hyprland 1"], 600.0);
    let (row, dot) = (rect_of(&rt, "nav-sentinel"), rect_of(&rt, "nav-sentinel/trouble-dot"));
    assert!(dot[0] > row[0] && dot[0] + dot[2] < row[0] + row[2] && badge(&rt).len() == 1, "{row:?} {dot:?}");
    assert_eq!(told(&rt), "1 thing needs attention");
    // Both tell what they are for where the pointer rests.
    let tip = |rt: &mut Runtime<AppState>| {
        let [x, y, w, h] = rect_of(rt, "nav-sentinel");
        rt.pointer_move(x + w / 2.0, y + h / 2.0);
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        rt.elements().into_iter().filter(|e| e.path.contains("/tip/")).filter_map(|e| e.text).collect::<Vec<_>>()
    };
    assert_eq!(tip(&mut rt), ["Sentinel: 1 thing needs attention"]);
    assert_eq!(tip(&mut open(&["disk sda", "disk sdb"], 1040.0)), ["2 things need attention"]);
    assert!(tip(&mut open(&[], 1040.0)).is_empty());
    assert_eq!(tip(&mut open(&[], 600.0)), ["Sentinel"]);
    for width in [1040.0, 600.0] {
        let rt = open(&["audio.volume"], width);
        assert!(badge(&rt).is_empty() && told(&rt).is_empty());
    }
}

/// The next window shows charts and lists the way they were left in the last one.
#[test]
fn a_window_opens_as_the_last_was_left() {
    let mut rt = app(machine(Hub::Monitor), (1040.0, 900.0));
    press(&mut rt, "span-Month");
    let next = AppState::remembering(rt.state.prefs.clone());
    assert_eq!((next.span, next.turned.len()), (Span::Month, 0));
    rt.state.turn(Metric::SoftwarePackages, 1);
    let next = AppState::remembering(rt.state.prefs.clone());
    assert_eq!((next.span, next.turned.as_slice()), (Span::Month, &[(Metric::SoftwarePackages, 1)][..]));

    // A list too short to have the control is in its usual order.
    let mut s = machine(Hub::Software);
    let usual = texts(&app(machine(Hub::Software), (1040.0, 900.0)));
    s.turned = next.turned;
    assert_eq!(texts(&app(s, (1040.0, 900.0))), usual);
}

/// A page that is chosen while it is open goes back to its top.
#[test]
fn the_open_page_goes_to_its_top() {
    let mut rt = app(machine(Hub::Monitor), (1040.0, 700.0));
    rt.poll = Some(atmos::live::poll);
    let down = |rt: &mut Runtime<AppState>| {
        rt.wheel(700.0, 400.0, -500.0);
        settle(rt);
        assert!(rt.state.scrolled.get()[0] > 400.0);
    };
    down(&mut rt);
    press(&mut rt, "nav-monitor");
    assert_eq!((rt.state.scrolled.get()[0], rt.state.active_hub), (0.0, Hub::Monitor));
    // By the search too, but what it finds on the page is gone to instead.
    down(&mut rt);
    press(&mut rt, "search");
    write(&mut rt, "monitor");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.scrolled.get()[0], 0.0);
    // It isn't one more page to go back from.
    assert!(rt.state.behind.is_empty());
}

/// The open page shows in the sidebar by its color alone: no name there gets wider or moves.
#[test]
fn the_sidebar_stays_as_it_is_from_page_to_page() {
    let mut rt = app(machine(Hub::Home), (1040.0, 2000.0));
    let names = |rt: &Runtime<AppState>| -> Vec<_> {
        let all = rt.elements().into_iter().filter(|e| e.path.contains("/nav-") && e.path.ends_with("/label"));
        all.map(|e| (e.path.to_string(), e.rect)).collect()
    };
    let before = names(&rt);
    assert_eq!(before.len(), Hub::ALL.len());
    for &hub in Hub::ALL {
        press(&mut rt, &format!("nav-{}", hub.slug()));
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, hub);
        assert_eq!(names(&rt), before, "{hub:?}");
    }
}

/// The page that another start of Atmos asks for is opened as from the sidebar. What is typed in a dialog isn't
/// lost for it: the page waits until that is closed.
#[test]
fn another_start_turns_the_window_to_its_page() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let call = |rt: &mut Runtime<AppState>, hub| {
        rt.state.called = hub;
        rt.invalidate();
        settle(rt);
    };
    press(&mut rt, "environment.set button");
    write(&mut rt, "EDITOR");
    call(&mut rt, Some(Call::Page(Hub::Sound)));
    assert_eq!((rt.state.active_hub, rt.state.typed("dialog-name")), (Hub::Environment, "EDITOR"));
    press(&mut rt, "dialog-cancel");
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, rt.state.called.is_none()), (Hub::Sound, true));

    // Tab goes on from the start of that page, wherever the keyboard was.
    let on = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
    for from in ["", "live", "page-menu"] {
        call(&mut rt, Some(Call::Page(Hub::Accounts)));
        if !from.is_empty() {
            press(&mut rt, from);
            key(&mut rt, Key::Escape);
            settle(&mut rt);
            assert_eq!(on(&rt).as_deref(), Some(from));
        }
        call(&mut rt, Some(Call::Page(Hub::Sound)));
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(on(&rt).as_deref(), Some("audio.output-trigger"), "from {from:?}");
    }
    rt.state.behind.truncate(1);

    // Over a search, too, and the way back leads to where the window was.
    key(&mut rt, Key::Text("/".into()));
    write(&mut rt, "night light");
    call(&mut rt, Some(Call::Page(Hub::Power)));
    assert_eq!((rt.state.active_hub, rt.state.search_query.as_str()), (Hub::Power, ""));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Sound);

    // Without a page, or on the one that is open, it stays as it is.
    for asked in [None, Some(Call::Page(Hub::Sound))] {
        call(&mut rt, asked.clone());
        assert_eq!((rt.state.active_hub, rt.state.behind.len()), (Hub::Sound, 1), "{asked:?}");
    }

    // A search starts over what was typed before, with the keyboard after its words. The page stays.
    for (words, typed, first) in
        [("night", " light", Some("Night light")), ("", "volume", Some("Volume")), ("", "", None)]
    {
        press(&mut rt, "page-menu");
        call(&mut rt, Some(Call::Search(words.into())));
        assert!(rt.state.overlay.is_none() && rt.state.search_open, "{words}");
        if !typed.is_empty() {
            write(&mut rt, typed);
            settle(&mut rt);
        }
        assert_eq!(rt.state.search_query, format!("{words}{typed}"));
        let shown = texts(&rt);
        assert!(first.is_none_or(|first| shown.iter().any(|t| t == first)), "{first:?} in {shown:?}");
        assert_eq!(rt.state.active_hub, Hub::Sound);
    }
}

/// The page in the breadcrumb opens a menu of those beside it, with the mouse and from the keyboard, also without the
/// service. Input is called like its group, and has one name for both.
#[test]
fn the_breadcrumb_leads_to_the_other_pages_of_its_group() {
    let shown = |rt: &Runtime<AppState>, path_end: &str| {
        rt.elements().iter().filter(|e| !e.exiting && e.path.ends_with(path_end)).count()
    };
    let is_open = |rt: &Runtime<AppState>| shown(rt, "/pages-menu") > 0;
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let title = rect_of(&rt, "/active-hub-label");
        press(&mut rt, "page-menu");
        settle(&mut rt);
        assert!(is_open(&rt));
        // It hangs from what it changes, which is the page and not the group.
        let [menu, trigger] = ["/pages-menu", "/page-menu"].map(|end| rect_of(&rt, end)[0]);
        assert!((menu - trigger).abs() < 1.0 && title[0] > trigger, "{width}: {menu}, {trigger}, {title:?}");
        assert_eq!((shown(&rt, "/page-sound/check"), shown(&rt, "/check")), (1, 1));
        assert_eq!(rect_of(&rt, "/active-hub-label"), title, "it moved");
        press(&mut rt, "page-disks");
        settle(&mut rt);
        assert!(!is_open(&rt));
        assert_eq!((rt.state.active_hub, rt.state.behind.len()), (Hub::Disks, 1));

        // The keyboard is on the open page, and goes on from there.
        rt.state.metrics.lose(Some("the Atmos service stopped"));
        rt.state.gone = Some((0.0, true));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "page-menu");
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(!is_open(&rt));
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(is_open(&rt), "it closes without the service");
        // As in any menu, the first shows where it is.
        (0..2).for_each(|_| key(&mut rt, Key::Down));
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!((rt.state.active_hub, is_open(&rt)), (Hub::Network, false));
        let on = rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
        assert_eq!(on.as_deref(), Some("page-menu"));
    }

    // Where there is only a dot in the sidebar, the menu has the number.
    let mut rt = app(machine(Hub::Home), (560.0, 720.0));
    let troubles = atmos::pages::troubles(&rt.state);
    assert!(troubles > 0 && shown(&rt, "/count") == 0);
    press(&mut rt, "page-menu");
    settle(&mut rt);
    let count = rt.elements().into_iter().find(|e| e.path.ends_with("/page-sentinel/count")).and_then(|e| e.text);
    assert_eq!((count, shown(&rt, "/count")), (Some(troubles.to_string()), 1));

    let mut rt = app(machine(Hub::Input), (560.0, 720.0));
    let bar = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == "Input").count();
    assert_eq!(bar(&rt), 2, "in the bar and as the title: {:?}", texts(&rt));
    press(&mut rt, "page-menu");
    settle(&mut rt);
    press(&mut rt, "page-keybindings");
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Keybindings);
}

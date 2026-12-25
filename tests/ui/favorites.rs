//! The favorites: the page that lists them, and their star.

use super::{announced, app, key, machine, press, rect_of, settle, text_size, texts};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};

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

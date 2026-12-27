//! The keyboard: where the focus is, goes, and shows.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{app, asked, key, machine, press, put_changes, rect_of, settle, write};
use atmos::metrics::Metric;
use atmos::{AppState, Hub};

/// Every control has the theme's focus ring. One that was forgotten falls back to Rune's own, in
/// a blue that belongs to no theme.
#[test]
fn the_focus_ring_is_the_themes() {
    let stray = rune::SystemAccent::DEFAULT.focus(true).premul(1.0);
    for hub in [Hub::Home, Hub::Sound, Hub::Appearance, Hub::Windows, Hub::Workspaces, Hub::Services] {
        let mut rt = app(machine(hub), (1040.0, 720.0));
        rt.set_tab_visits_controls(true);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..400 {
            key(&mut rt, Key::Tab);
            let focused = rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
            assert!(rt.instances.iter().all(|i| i.border != stray), "{hub:?}: {focused}");
            if !seen.insert(focused) {
                break; // once around
            }
        }
        // The search, the open page, the star, and what is on the page.
        assert!(seen.len() >= 6, "{hub:?}: Tab reached only {seen:?}");
    }
}

/// A shortcut is one cap for each key, and is still read out whole.
#[test]
fn shortcuts_are_drawn_as_keys() {
    let rt = app(machine(Hub::Keybindings), (1040.0, 1600.0));
    let row = |end: &str| {
        let all = rt.elements();
        let label = all.iter().find(|e| e.path.ends_with(&format!("{end}/control/keys"))).and_then(|e| e.label.clone());
        let caps = all.iter().filter(|e| e.path.contains(&format!("{end}/control/keys/")));
        (label.unwrap_or_default(), caps.filter_map(|e| e.text.clone()).collect::<Vec<_>>())
    };
    assert_eq!(
        row("Super + Shift + Q"),
        ("Super + Shift + Q".into(), ["Super", "Shift", "Q"].map(String::from).into())
    );
    assert_eq!(row("AudioMute"), ("Mute".into(), vec!["Mute".into()]));
}

/// Whoever moves the focus with the keys is told what an icon is, too, and how to do without it.
#[test]
fn the_focus_brings_the_tooltip() {
    let tip = |rt: &Runtime<AppState>| -> Vec<String> {
        rt.elements().into_iter().filter(|e| e.path.contains("/tip/")).filter_map(|e| e.text).collect()
    };
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(rt);
    };
    let mut s = machine(Hub::Home);
    s.open(Hub::Sound);
    // Narrow enough for the sidebar to be icons.
    let mut rt = app(s, (700.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..60 {
        tab(&mut rt);
        let all = rt.elements();
        let at = all.iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default();
        seen.insert(at, tip(&rt));
    }
    assert_eq!(seen["nav-sound"], ["Sound"]);
    assert_eq!(seen["back"], ["Back to Home", "Alt", "Left"]);
    assert_eq!(seen["favorite"], ["Add to Favorites", "Ctrl", "D"]);

    // Tab takes it away, and so does Escape. Passing by with the key held shows none.
    for _ in 0..60 {
        if !tip(&rt).is_empty() {
            break;
        }
        tab(&mut rt);
    }
    assert!(!tip(&rt).is_empty());
    key(&mut rt, Key::Tab);
    settle(&mut rt);
    assert!(tip(&rt).is_empty(), "{:?}", tip(&rt));
    rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(&mut rt);
    for _ in 0..60 {
        if !tip(&rt).is_empty() {
            break;
        }
        tab(&mut rt);
    }
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(tip(&rt).is_empty());
}

/// A page that was just opened scrolls with the keys, as in a browser, without anything on it having
/// the focus first.
#[test]
fn an_opened_page_scrolls_with_the_keys() {
    let space = || Key::Text(" ".into());
    let go = |rt: &mut Runtime<AppState>, k: Key, shift: bool| {
        rt.key(KeyEvent { key: k.clone(), mods: Mods { shift, ..Mods::default() } });
        rt.key_up(KeyEvent { key: k, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
        assert_eq!(rt.state.active_hub, Hub::Network);
        rt.state.scroll.at.get()
    };
    let open = |hub| {
        let mut rt = app(machine(hub), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        rt
    };
    let mut rt = open(Hub::Network);
    let most = go(&mut rt, Key::End, false);
    assert!(most[1] > 300.0 && most[0] == most[1], "{most:?}");
    assert_eq!(go(&mut rt, Key::Home, false)[0], 0.0);
    // Opened from the sidebar, its entry there has the focus.
    let mut pressed = open(Hub::Bluetooth);
    press(&mut pressed, "nav-network");
    for rt in [&mut rt, &mut pressed] {
        let page = go(rt, Key::PageDown, false)[0];
        assert!(page > 300.0 && page < most[1], "{page}");
        assert_eq!(go(rt, Key::PageUp, false)[0], 0.0);
        assert_eq!(go(rt, space(), false)[0], page);
        assert_eq!(go(rt, space(), true)[0], 0.0);
    }

    // Where they mean something else, they still do.
    press(&mut rt, "search");
    write(&mut rt, "wifi ");
    key(&mut rt, Key::PageDown);
    settle(&mut rt);
    assert_eq!((rt.state.search.query.as_str(), rt.state.scroll.at.get()[0]), ("wifi ", 0.0));
    key(&mut rt, Key::Escape);
    let page = go(&mut rt, Key::PageDown, false);
    press(&mut rt, "network.dns-trigger");
    assert_eq!(go(&mut rt, Key::Home, false), page);
    assert!(rt.state.overlay.is_some());
}

/// Up and Down scroll a page, whether nothing on it has the focus or a button. In the sidebar they open the next
/// one, and a menu keeps them.
#[test]
fn arrows_read_the_page() {
    let mut rt = app(machine(Hub::Network), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let go = |rt: &mut Runtime<AppState>, to: Key| {
        key(rt, to);
        settle(rt);
        (rt.state.active_hub, rt.state.scroll.at.get()[0])
    };
    let at = |y: f32| (Hub::Network, y);
    assert_eq!(go(&mut rt, Key::Up), at(0.0));
    assert_eq!(go(&mut rt, Key::Down), at(60.0));
    // However quickly they follow each other, each one counts.
    for _ in 0..3 {
        key(&mut rt, Key::Down);
        for _ in 0..2 {
            rt.frame(1.0 / 60.0);
        }
    }
    settle(&mut rt);
    assert_eq!(rt.state.scroll.at.get()[0], 240.0);
    assert_eq!(go(&mut rt, Key::Up), at(180.0));
    // What was scrolled otherwise since is where it goes on from.
    assert_eq!(go(&mut rt, Key::Home), at(0.0));
    assert_eq!(go(&mut rt, Key::Down), at(60.0));
    let (_, end) = go(&mut rt, Key::End);
    assert_eq!(go(&mut rt, Key::Down), at(end));
    assert_eq!(go(&mut rt, Key::Up), at(end - 60.0));

    let mut rt = app(machine(Hub::Network), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    let focused = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
    for _ in 0..90 {
        if focused(&rt).is_none_or(|key| !key.ends_with(" button")) {
            key(&mut rt, Key::Tab);
        }
    }
    settle(&mut rt);
    let (on, from) = (focused(&rt).unwrap(), rt.state.scroll.at.get()[0]);
    assert!(on.ends_with(" button"), "{on}");
    assert_eq!((go(&mut rt, Key::Down), focused(&rt)), (at(from + 60.0), Some(on)));
    press(&mut rt, "nav-network");
    assert_eq!(go(&mut rt, Key::Down).0, Hub::ALL[Hub::ALL.iter().position(|&hub| hub == Hub::Network).unwrap() + 1]);
}

/// Enter presses what has the focus, as Space does, but for what is only disabled for now.
#[test]
fn enter_presses_what_has_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        let on = rt.elements().into_iter().find(|e| e.focused);
        on.map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap_or_default()
    };
    let reach = |rt: &mut Runtime<AppState>, to: &str| {
        for _ in 0..90 {
            if focused(rt) == to {
                return;
            }
            key(rt, Key::Tab);
        }
        panic!("Tab doesn't reach {to}");
    };
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    reach(&mut rt, "favorite");
    key(&mut rt, Key::Enter);
    assert!(rt.state.is_starred(Hub::System));
    assert_eq!(asked(&mut rt)["key"], "atmos.favorites");
    reach(&mut rt, "system.automatic_updates");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["key"], "system.automatic_updates");

    // Closing a menu or a dialog gives the focus back to what opened it.
    for (hub, opener) in [(Hub::Input, "input.caps_lock-trigger"), (Hub::System, "system.hostname button")] {
        for by in [Key::Enter, Key::Text(" ".into())] {
            for outside in [false, true] {
                let mut rt = app(machine(hub), (1040.0, 1200.0));
                reach(&mut rt, opener);
                key(&mut rt, by.clone());
                settle(&mut rt);
                assert!(rt.state.overlay.is_some(), "{by:?} doesn't press {opener}");
                if outside {
                    rt.pointer_down(1000.0, 10.0);
                    rt.frame(1.0 / 60.0);
                    rt.pointer_up(1000.0, 10.0);
                } else {
                    key(&mut rt, Key::Escape);
                }
                settle(&mut rt);
                assert!(rt.state.overlay.is_none());
                assert_eq!(focused(&rt), opener);
            }
        }
    }

    // In a dialog, Enter on Cancel takes back rather than goes on.
    let button = "list software.packages package-3 button 0";
    let packages = || {
        let mut s = machine(Hub::Software);
        let row =
            |i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"});
        let rows: Vec<_> = (0..9).map(row).collect();
        let packages = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
        app(s, (1040.0, 1200.0))
    };
    let mut rt = packages();
    press(&mut rt, button);
    reach(&mut rt, "dialog-cancel");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());
    // The button waits for what it started, and still has the focus.
    press(&mut rt, button);
    reach(&mut rt, "dialog-accept");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "software.remove");
    assert_eq!(focused(&rt), button);
    for by in [Key::Enter, Key::Text(" ".into())] {
        key(&mut rt, by);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none(), "it is pressed while it waits");
    }
}

/// The keyboard goes along with a link, and comes back to it. Nothing that can't be seen is ever in the way.
#[test]
fn links_take_the_focus_along() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string())
    };
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(rt);
        focused(rt)
    };
    let links = [(Hub::Disks, "open-monitor", "span-Day"), (Hub::Accounts, "open-security", "security.firewall")];
    for (from, link, first) in links {
        for width in [1040.0, 600.0] {
            let mut rt = app(machine(from), (width, 700.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            let known = machine(from);
            let steps = (0..80).position(|_| tab(&mut rt).as_deref() == Some(link));
            assert!(steps.is_some(), "Tab doesn't come to {link}");
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            let there = rt.state.active_hub;
            assert_ne!(there, from);
            assert_eq!(focused(&rt).as_deref(), Some("landing"));
            let all = machine(there);
            for metric in atmos::pages::metrics(there) {
                rt.state.metrics.put(metric, all.metrics.get(metric).clone());
            }
            rt.invalidate();
            settle(&mut rt);
            rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
            settle(&mut rt);
            for metric in atmos::pages::metrics(from) {
                rt.state.metrics.put(metric, known.metrics.get(metric).clone());
            }
            rt.invalidate();
            settle(&mut rt);
            assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (from, Some(link)));

            // Tab goes on from the start of the page, and never comes to it again.
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            for metric in atmos::pages::metrics(there) {
                rt.state.metrics.put(metric, all.metrics.get(metric).clone());
            }
            rt.invalidate();
            settle(&mut rt);
            assert_eq!(tab(&mut rt).as_deref(), Some(first));
            for _ in 0..60 {
                assert_ne!(tab(&mut rt).as_deref(), Some("landing"));
            }
        }
    }
}

/// So does "Show", in a list and on a notice, and the keys that move a page still do so after it.
#[test]
fn what_is_shown_has_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string())
    };
    let tab_to = |rt: &mut Runtime<AppState>, end: &str, shift: bool| {
        for _ in 0..120 {
            rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift, ..Mods::default() } });
            rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
            settle(rt);
            if focused(rt).is_some_and(|key| key.ends_with(end)) {
                return focused(rt).unwrap();
            }
        }
        panic!("Tab doesn't come to {end}");
    };
    let fill = |rt: &mut Runtime<AppState>| {
        let known = machine(rt.state.active_hub);
        for metric in atmos::pages::metrics(rt.state.active_hub) {
            rt.state.metrics.put(metric, known.metrics.get(metric).clone());
        }
        rt.invalidate();
        settle(rt);
    };
    let start = |hub: Hub, height: f32| {
        let mut rt = app(machine(hub), (1040.0, height));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt
    };

    let mut rt = start(Hub::Sentinel, 700.0);
    let show = tab_to(&mut rt, " show", false);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    fill(&mut rt);
    assert_ne!(rt.state.active_hub, Hub::Sentinel);
    // All there is to press in the list of disks.
    let more = "list disks.mounted ∕run∕media∕user∕My stick more";
    assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (Hub::Disks, Some(more)));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    settle(&mut rt);
    fill(&mut rt);
    assert_eq!((rt.state.active_hub, focused(&rt)), (Hub::Sentinel, Some(show)));

    let mut rt = start(Hub::Network, 2600.0);
    press(&mut rt, "network.speed_test button");
    press(&mut rt, "nav-sound");
    rt.state.metrics.answer(1_000_001, Ok("512 Mbit/s down".into()));
    rt.invalidate();
    settle(&mut rt);
    // Notices are last, and don't stay long.
    tab_to(&mut rt, "toast-show", true);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    fill(&mut rt);
    assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (Hub::Network, Some("network.speed_test button")));

    let mut rt = start(Hub::Accounts, 500.0);
    tab_to(&mut rt, "open-security", false);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    fill(&mut rt);
    key(&mut rt, Key::End);
    settle(&mut rt);
    assert!(rt.state.scroll.at.get()[0] > 0.0, "End goes to the end of the page");
    let end = rt.state.scroll.at.get()[0];
    key(&mut rt, Key::Up);
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, rt.state.scroll.at.get()[0]), (Hub::Security, end - 60.0), "Up reads on");
}

/// A tooltip waits until the pointer rests. The next one doesn't, if the pointer comes from one: along
/// a row of icons each says at once what it is.
#[test]
fn the_next_tooltip_comes_at_once() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    rt.poll = Some(atmos::live::poll);
    let tip =
        |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
    let frames = |rt: &mut Runtime<AppState>, seconds: f32| {
        (0..(seconds * 60.0).round() as usize).for_each(|_| _ = rt.frame(1.0 / 60.0));
    };
    let point = |rt: &mut Runtime<AppState>, key: Option<&str>| {
        let (x, y) = key.map_or((1030.0, 1590.0), |key| rt.find(key).unwrap());
        rt.pointer_move(x, y);
    };
    point(&mut rt, Some("accent-blue"));
    frames(&mut rt, 0.2);
    assert_eq!(tip(&rt), None, "it doesn't wait");
    frames(&mut rt, 0.4);
    assert_eq!(tip(&rt).as_deref(), Some("Blue"));

    // Across the gap between them.
    point(&mut rt, None);
    frames(&mut rt, 0.1);
    assert_eq!(rt.state.tips.on, None);
    point(&mut rt, Some("accent-teal"));
    frames(&mut rt, 0.1);
    assert_eq!(tip(&rt).as_deref(), Some("Teal"));
    // It stays while the pointer does, and no longer, however long that is.
    for rests in [0.1, 0.3, 0.4, 0.5, 0.7, 1.0] {
        point(&mut rt, Some("accent-red"));
        frames(&mut rt, 0.6);
        point(&mut rt, None);
        frames(&mut rt, 0.1);
        point(&mut rt, Some("accent-teal"));
        frames(&mut rt, rests);
        assert_eq!(rt.state.tips.on.as_deref(), Some("accent-teal"), "{rests}");
        point(&mut rt, None);
        frames(&mut rt, 0.5);
        assert_eq!((tip(&rt), &rt.state.tips.on), (None, &None), "after {rests}");
    }

    // After a while the next one waits again.
    point(&mut rt, None);
    frames(&mut rt, 0.5);
    point(&mut rt, Some("accent-green"));
    frames(&mut rt, 0.2);
    assert_eq!(tip(&rt), None);
    frames(&mut rt, 0.4);
    assert_eq!(tip(&rt).as_deref(), Some("Green"));
}

/// A button at the top that has nothing left to do keeps the keyboard, if it was just pressed. Tab goes on
/// from there, and passes it by from then on.
#[test]
fn a_button_that_is_spent_keeps_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).map(|key| key.to_string()).unwrap_or_default()
    };
    // All that Tab comes to until it is back at the first.
    let round = |rt: &mut Runtime<AppState>| {
        let mut all: Vec<String> = Vec::new();
        loop {
            key(rt, Key::Tab);
            settle(rt);
            let on = focused(rt);
            if all.contains(&on) {
                return all;
            }
            all.push(on);
        }
    };
    let off = |rt: &Runtime<AppState>, key: &str| {
        let all = super::spoken(rt);
        let node = all.iter().map(|(node, _)| node).find(|node| node["key"] == key).unwrap();
        node["states"].as_array().is_some_and(|states| states.contains(&json!("disabled")))
    };
    for (buttons, by) in [
        (["take-back", "make-again"], Key::Enter),
        (["take-back", "make-again"], Key::Text(" ".into())),
        (["back", "forward"], Key::Enter),
        (["back", "forward"], Key::Text(" ".into())),
    ] {
        let mut rt = app(machine(Hub::Input), (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        // atmosd lists what is left to do.
        let lists = |rt: &mut Runtime<AppState>, next: &str| {
            let row = json!({"id": "1", "name": "input.natural_scroll", "was": "true", "now": "false", next: true, "next": next});
            put_changes(&mut rt.state, [row]);
            rt.invalidate();
            settle(rt);
        };
        if buttons[0] == "back" {
            press(&mut rt, "nav-sound");
            settle(&mut rt);
        } else {
            lists(&mut rt, "undo");
        }
        for button in buttons {
            for _ in 0..80 {
                if focused(&rt) == button {
                    break;
                }
                key(&mut rt, Key::Tab);
                settle(&mut rt);
            }
            assert!(focused(&rt) == button && !off(&rt, button), "{button}");
            key(&mut rt, by.clone());
            settle(&mut rt);
            match button {
                "take-back" => lists(&mut rt, "redo"),
                "make-again" => lists(&mut rt, "undo"),
                _ => {}
            }
            assert_eq!(focused(&rt), button, "{by:?}");
            assert!(off(&rt, button), "{button}");
            // Once more does nothing.
            let (hub, asked) = (rt.state.active_hub, rt.state.metrics.unsent.len());
            key(&mut rt, by.clone());
            settle(&mut rt);
            assert_eq!((rt.state.active_hub, rt.state.metrics.unsent.len()), (hub, asked));
            key(&mut rt, Key::Tab);
            settle(&mut rt);
            assert!(!["", "search", button].contains(&focused(&rt).as_str()), "{button}: {}", focused(&rt));
            round(&mut rt);
            assert!(!round(&mut rt).iter().any(|on| on == button), "{button} is in the way");
        }
    }
}

/// The ring keeps clear of what has a color of its own, or it would only make that look larger. Around
/// the rest it is close.
#[test]
fn the_focus_ring_stands_out_from_what_is_colored() {
    let gap = |rt: &Runtime<AppState>, around: &str| {
        let ring = atmos::theme::Paint::new(rt.state.palette(), false, 1.0).ring.premul(1.0);
        let all = rt.elements();
        // A switch is in its row.
        let is = |path: &str| match around.strip_suffix(" switch") {
            Some(row) => path.contains(row) && path.ends_with("/switch"),
            None => path.ends_with(around),
        };
        let of = all.iter().find(|e| is(&e.path)).unwrap_or_else(|| panic!("no {around}")).rect;
        let rings: Vec<_> = rt.instances.iter().filter(|i| i.border == ring).collect();
        assert_eq!(rings.len(), 1, "{around}");
        (of[2] - rings[0].rect[2]).abs() / 2.0 - atmos::ui::kit::RING
    };
    let tab_to = |rt: &mut Runtime<AppState>, to: &str| {
        for _ in 0..80 {
            key(rt, Key::Tab);
            settle(rt);
            if rt.elements().iter().any(|e| e.focused && e.key.as_deref() == Some(to)) {
                return;
            }
        }
        panic!("Tab doesn't come to {to}");
    };
    for (hub, to, around, clear) in [
        (Hub::Sound, "audio.output-trigger", "/audio.output-trigger", 0.0),
        (Hub::Sound, "audio.muted", "/audio.muted switch", 2.0),
        (Hub::Sound, "audio.microphone_muted", "/audio.microphone_muted switch", 2.0),
        (Hub::Appearance, "theme-tokyo-night", "/theme-tokyo-night", 2.0),
        (Hub::Profiles, "profiles.save button", "/profiles.save button", 0.0),
    ] {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        tab_to(&mut rt, to);
        let got = gap(&rt, around);
        // To whole pixels.
        assert!((got - clear).abs() <= 0.5, "{to}: {got}");
    }
    let mut rt = app(machine(Hub::Profiles), (1040.0, 900.0));
    press(&mut rt, "list profiles.saved Night › Remove");
    settle(&mut rt);
    for (to, clear) in [("dialog-accept", 2.0), ("dialog-cancel", 0.0)] {
        tab_to(&mut rt, to);
        let got = gap(&rt, &format!("/{to}"));
        assert!((got - clear).abs() <= 0.5, "{to}: {got}");
    }
}

/// After a search the ring is drawn by the app, for Return isn't a key that Rune shows it for. It is on
/// one thing at a time all the same: not behind a dialog or a menu, and back once that closes.
#[test]
fn the_ring_goes_into_a_dialog_and_comes_back() {
    let around = |rt: &Runtime<AppState>| {
        let ring = atmos::theme::Paint::new(rt.state.palette(), false, 1.0).ring.premul(1.0);
        let all: Vec<_> = rt.instances.iter().filter(|i| i.border == ring).map(|i| i.rect).collect();
        let at = |[x, y, w, h]: [f32; 4]| (x + w / 2.0, y + h / 2.0);
        let inside = |(x, y): (f32, f32), [l, t, w, h]: [f32; 4]| x > l && x < l + w && y > t && y < t + h;
        let elements = rt.elements();
        // The last there is what is on top. What can't be reached has no name here.
        let on = |rect| {
            elements
                .iter()
                .rfind(|e| e.focusable && inside(at(rect), e.rect))
                .and_then(|e| e.key.clone())
                .unwrap_or_default()
        };
        all.into_iter().map(on).collect::<Vec<_>>()
    };
    for (hub, asked, control, within) in [
        (Hub::Security, "skip password prompts", "security.passwordless_minutes button", Some("dialog-cancel")),
        (Hub::Environment, "add a variable", "environment.set button", None),
        (Hub::Input, "keyboard layout", "input.layout-trigger", None),
    ] {
        let mut rt = app(machine(hub), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, asked);
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        rt.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() });
        settle(&mut rt);
        assert_eq!(around(&rt), [control], "{asked}");
        key(&mut rt, Key::Text(" ".into()));
        settle(&mut rt);
        assert!(rt.state.overlay.is_some(), "{asked}");
        assert_eq!(around(&rt), within.into_iter().collect::<Vec<_>>(), "{asked}");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert_eq!((around(&rt), rt.state.overlay.is_none()), (vec![control.to_string()], true), "{asked}");
    }
}

/// A row that is cut off at the end of the window is whole after Page Down, though the headings of its list are
/// over the page. That goes for a low window, too, and with the focus on the page.
#[test]
fn no_row_is_passed_by_a_page_key() {
    let row = |i: usize| json!({"id": format!("app{i:02}"), "name": format!("App {i:02}"), "comment": "What it is for", "source": "You", "icon": "", "at_login": false});
    let rows: Vec<_> = (0..22).map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    for (height, focused) in [(420.0, false), (700.0, false), (700.0, true)] {
        let mut s = machine(Hub::Applications);
        s.metrics.put(Metric::AppsInstalled, serde_json::from_value(table.clone()).unwrap());
        let mut rt = app(s, (1040.0, height));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        if focused {
            press(&mut rt, "list apps.installed order-App");
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..12 {
            let heads = rect_of(&rt, "list apps.installed heads");
            for i in 0..22 {
                let key = format!("/list apps.installed app{i:02}");
                let Some(row) = rt.elements().into_iter().find(|e| e.path.ends_with(&key)) else { continue };
                let [_, y, _, h] = row.rect;
                if y >= heads[1] + heads[3] - 1.0 && y + h <= height {
                    seen.insert(i);
                }
            }
            key(&mut rt, Key::PageDown);
            settle(&mut rt);
        }
        assert_eq!(seen.len(), 22, "{height}, {focused}: only {seen:?}");
        let [at, most] = rt.state.scroll.at.get();
        assert_eq!(at, most);
    }
}

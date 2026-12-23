//! The keyboard: where the focus is, goes, and shows.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{app, asked, key, machine, press, settle, write};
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
    assert_eq!(seen["favorite"], ["Add to Favorites"]);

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
        rt.state.scrolled.get()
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
    assert_eq!((rt.state.search_query.as_str(), rt.state.scrolled.get()[0]), ("wifi ", 0.0));
    key(&mut rt, Key::Escape);
    let page = go(&mut rt, Key::PageDown, false);
    press(&mut rt, "network.dns-trigger");
    assert_eq!(go(&mut rt, Key::Home, false), page);
    assert!(rt.state.overlay.is_some());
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
    assert!(rt.state.prefs.is_favorite(Hub::System));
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
    // There is nothing to press in the list of disks.
    assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (Hub::Disks, Some("landing")));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    settle(&mut rt);
    fill(&mut rt);
    assert_eq!((rt.state.active_hub, focused(&rt)), (Hub::Sentinel, Some(show)));

    let mut rt = start(Hub::Network, 1400.0);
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
    assert!(rt.state.scrolled.get()[0] > 0.0, "End goes to the end of the page");
    key(&mut rt, Key::Down);
    settle(&mut rt);
    assert_ne!(rt.state.active_hub, Hub::Security, "Down goes to the next page");
}

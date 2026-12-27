//! The sidebar.

use super::{app, key, machine, press, reading, rect_of, settle, spoken, text_size, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

#[test]
fn every_page_opens_from_the_sidebar() {
    let mut rt = app(AppState::default(), (1040.0, 2000.0));
    for &hub in Hub::ALL {
        press(&mut rt, &format!("nav-{}", hub.slug()));
        assert_eq!(rt.state.active_hub, hub);
    }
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
            (rt.state.active_hub, on(&rt), rt.state.trail.behind.len())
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

/// The list of pages is only made again when something in it is another. Whatever happens, it is as in a window that
/// has just been opened.
#[test]
fn the_pages_are_never_out_of_date() {
    fn single(s: &mut AppState, metric: Metric, value: Value) {
        s.metrics
            .put(metric, Reading { state: State::Ok, values: [(String::new(), value)].into(), ..Reading::default() });
    }
    type Change = fn(&mut AppState);
    let changes: [(&str, Change); 9] = [
        ("another page", |s| s.open(Hub::Sound)),
        ("a favorite", |s| s.toggle_favorite(Hub::Sound)),
        ("a problem less", |s| {
            let mut problems = s.metrics.get(Metric::DiagnosticsProblems).clone();
            problems.rows.pop();
            s.metrics.put(Metric::DiagnosticsProblems, problems);
        }),
        ("no problems", |s| {
            s.metrics.put(Metric::DiagnosticsProblems, Reading { state: State::Ok, ..Reading::default() });
        }),
        ("another theme", |s| {
            let colors = [("background", "#fafafa"), ("foreground", "#202020"), ("accent", "#c02040")];
            let rows = colors.map(|(name, value)| json!({"name": name, "value": value}));
            s.metrics
                .put(Metric::AppearanceColors, Reading { state: State::Ok, rows: rows.into(), ..Reading::default() });
        }),
        ("high contrast", |s| single(s, Metric::AccessibilityHighContrast, Value::Flag(true))),
        ("square corners", |s| single(s, Metric::WindowsRounding, Value::Number(0.0))),
        ("larger text", |s| text_size(s, 14.0)),
        ("folded", |s| _ = s.fold_sidebar(false)),
    ];
    let looks = |rt: &rune::Runtime<AppState>| {
        let all = rt.elements().into_iter().filter(|e| e.path.contains("/nav-scroll") && !e.exiting);
        let all = all.map(|e| {
            format!("{} {:?} {:?} {:?} {:?} {:?} {}", e.path, e.label, e.text, e.rect, e.fill, e.text_color, e.radius)
        });
        all.collect::<Vec<_>>()
    };
    let size = (1200.0, 1600.0);
    let mut rt = app(machine(Hub::Home), size);
    let mut before = looks(&rt);
    for (n, (what, change)) in changes.iter().enumerate() {
        change(&mut rt.state);
        rt.invalidate();
        settle(&mut rt);
        let mut fresh = machine(Hub::Home);
        changes[..=n].iter().for_each(|(_, change)| change(&mut fresh));
        let now = looks(&rt);
        assert!(now.len() > 50, "{what}");
        assert_eq!(now, looks(&app(fresh, size)), "{what}");
        // What a favorite is shows only in its menu.
        assert!(*what == "a favorite" || now != before, "{what} changes nothing");
        before = now;
    }
}

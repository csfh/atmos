//! What menus and their buttons look like.

use super::choices;
use crate::{
    RED, app, asked, key, machine, press, reading, rect_of, settle, single, spoken, text_size, texts,
    with_another_display, write,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// With no room below, a menu opens above and stays there while its options are searched.
#[test]
fn a_menu_keeps_its_side() {
    let state = || {
        let mut s = machine(Hub::System);
        let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
        zones.options =
            (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
        s.metrics.put(Metric::SystemTimezone, zones);
        s
    };
    let place = |rt: &Runtime<AppState>, end: &str| {
        rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
    };
    let low = place(&app(state(), (1040.0, 1400.0)), "system.timezone-trigger")[1];
    // The lower window has room below for what the search leaves, but not for all options.
    for (height, up) in [(1400.0, false), (low + 170.0, true)] {
        let mut rt = app(state(), (1040.0, height));
        press(&mut rt, "system.timezone-trigger");
        let mut at = None;
        for query in ["", "zone 27", "mars"] {
            write(&mut rt, query);
            let ([_, y, _, h], [_, top, _, tall]) =
                (place(&rt, "system.timezone-trigger"), place(&rt, "system.timezone-menu"));
            let gap = if up { y - (top + tall) } else { top - (y + h) };
            assert!((gap - 4.0).abs() < 0.6, "{height} {query:?}: trigger at {y}, menu {top} to {}", top + tall);
            // The field that is typed in stays where it is.
            let field = place(&rt, "/menu-find-box")[1];
            assert!((*at.get_or_insert(field) - field).abs() < 0.6, "{height} {query:?}: the field moves to {field}");
        }
    }
}

const LONG: &str = "Family 17h/19h HD Audio Controller Analog Stereo and Digital Surround 5.1 (IEC958)";

/// Long names can be read whole: short menus wrap them, and searched ones tell the highlighted
/// one beside the menu, for the pointer and the keyboard alike.
#[test]
fn long_options_can_be_read_whole() {
    let tip = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let what = all.iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text.clone());
        what.map(|what| (what, all.iter().find(|e| e.path.ends_with("/tip")).unwrap().rect))
    };
    for (w, size) in [(1040.0, 12.0), (560.0, 12.0), (1040.0, 19.0)] {
        // A short menu.
        let mut s = choices(&["One".into(), LONG.into(), "Three".into()], "One");
        text_size(&mut s, size);
        let mut rt = app(s, (w, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        let menu = rect_of(&rt, "system.timezone-menu");
        assert!(menu[0] >= 0.0 && menu[0] + menu[2] <= w, "{menu:?} leaves a window {w} wide");
        let of = |name: &str| rect_of(&rt, &format!("option-{name}"));
        let (one, long, three) = (of("One"), of(&LONG.replace('/', "∕")), of("Three"));
        assert!(long[3] > one[3] * 1.4, "the long name is cut off: {long:?} and {one:?}");
        assert!(long[1] >= one[1] + one[3] && three[1] >= long[1] + long[3]);

        let mut names: Vec<_> = (0..40).map(|i| format!("Zone {i}")).collect();
        names[2] = LONG.into();
        let open = || {
            let mut s = choices(&names, "Zone 1");
            text_size(&mut s, size);
            let mut rt = app(s, (w, 1200.0));
            press(&mut rt, "system.timezone-trigger");
            rt
        };
        let mut rt = open();
        assert_eq!(tip(&rt), None, "nothing is cut off yet");
        key(&mut rt, Key::Down);
        settle(&mut rt);
        let (what, [x, y, tw, th]) = tip(&rt).expect("the keyboard tells nothing");
        assert_eq!(what, LONG);
        assert!(x >= 0.0 && x + tw <= w);
        let words = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).unwrap().rect;
        assert!(words[2] <= tw && words[3] <= th, "the words {words:?} leave their box, {tw} by {th}");
        let find = rect_of(&rt, "/menu-find-box");
        let menu = rect_of(&rt, "system.timezone-menu");
        let beside = x + tw <= menu[0] || x >= menu[0] + menu[2];
        assert!(beside || y >= find[1] + find[3] || y + th <= find[1], "it covers the search field");
        assert!(beside || w < 1000.0 || size > 12.0, "there is room beside the menu");
        key(&mut rt, Key::Down);
        settle(&mut rt);
        assert_eq!(tip(&rt), None, "it stays for an option that isn't cut off");

        let mut rt = open();
        let (x, y) = rt.find(&format!("option-{}", LONG.replace('/', "∕"))).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(tip(&rt).map(|(what, _)| what).as_deref(), Some(LONG));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!((tip(&rt), asked(&mut rt)["value"].as_str()), (None, Some(LONG)));
    }
}

/// The choices of a control stand apart as far as they are from its edge, and the thumb is on the chosen one.
#[test]
fn choices_side_by_side_do_not_touch() {
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    let of = |rt: &Runtime<AppState>, value: &str| rect_of(rt, &format!("/bar.position-{value}"));
    let (all, options) = (rect_of(&rt, "/bar.position-options"), rt.state.options(Metric::BarPosition));
    let names: Vec<_> = options.iter().map(|o| o.value.clone()).collect();
    let rects: Vec<_> = names.iter().map(|name| of(&rt, name)).collect();
    assert!(rects.len() > 1);
    assert_eq!(rects[0][0] - all[0], 2.0);
    for pair in rects.windows(2) {
        assert_eq!(pair[1][0] - pair[0][0] - pair[0][2], 2.0);
    }
    let last = rects.last().unwrap();
    assert_eq!(all[0] + all[2] - last[0] - last[2], 2.0);
    for (name, rect) in names.iter().zip(&rects) {
        rt.state.metrics.put(
            Metric::BarPosition,
            Reading { options: options.clone(), ..single(State::Ok, Value::Text(name.clone())) },
        );
        rt.invalidate();
        settle(&mut rt);
        let thumb = rt
            .elements()
            .iter()
            .find(|e| e.path.contains("/bar.position-options") && e.path.ends_with("/thumb"))
            .unwrap()
            .rect;
        assert!((thumb[0] - rect[0]).abs() < 0.6 && (thumb[2] - rect[2]).abs() < 0.6, "{name}: {thumb:?} and {rect:?}");
    }
}

/// The pickers of a list are below each other, and so are the switches, though only some can be flipped.
#[test]
fn the_pickers_of_workspaces_line_up() {
    for width in [560.0, 1040.0] {
        let rt = app(with_another_display(Hub::Workspaces), (width, 2000.0));
        let all = rt.elements();
        let ends = |what: &str| {
            let of = all
                .iter()
                .filter(|e| e.key.as_deref().is_some_and(|k| k.contains("workspaces.rules") && k.ends_with(what)));
            of.map(|e| e.rect[0] + e.rect[2]).collect::<Vec<_>>()
        };
        let pickers = ends("-trigger");
        assert!(pickers.len() >= 10 && !ends(" switch").is_empty(), "{pickers:?}");
        assert!(pickers.iter().all(|end| (end - pickers[0]).abs() < 0.5), "{pickers:?}");
        let switches = ends(" switch");
        assert_eq!(switches.len(), pickers.len());
        assert!(switches.iter().all(|end| (end - switches[0]).abs() < 0.5), "{switches:?}");
    }
}

/// The menu of an app to open things with has the apps' icons. One without gets a plain one, also where
/// none has any. Other menus have no room for them.
#[test]
fn a_menu_of_apps_has_their_icons() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-menu-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("icon.png");
    std::fs::write(&file, RED).unwrap();
    let mut s = machine(Hub::Defaults);
    let mut browser = s.metrics.get(Metric::DefaultsBrowser).clone();
    browser.options.iter_mut().filter(|o| !o.icon.is_empty()).for_each(|o| o.icon = file.to_str().unwrap().into());
    s.metrics.put(Metric::DefaultsBrowser, browser);
    let mut rt = app(s, (1040.0, 900.0));
    let under = |rt: &Runtime<AppState>, place: &str| {
        rt.elements().iter().filter(|e| e.path.contains(place) && e.path.ends_with("/icon")).count()
    };
    assert_eq!(under(&rt, "defaults.browser-trigger"), 1);
    assert_eq!(under(&rt, "defaults.agent-trigger"), 1);

    press(&mut rt, "defaults.browser-trigger");
    settle(&mut rt);
    let glyphs = rt.elements().iter().filter(|e| e.path.contains("/option-") && e.path.ends_with("/glyph")).count();
    assert_eq!((under(&rt, "/option-"), glyphs), (2, 1), "Firefox has its own, Chromium a plain one");
    let left = |rt: &Runtime<AppState>, value: &str| rect_of(rt, &format!("option-{value} name"))[0];
    assert_eq!(left(&rt, "firefox"), left(&rt, "chromium"));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    press(&mut rt, "defaults.agent-trigger");
    settle(&mut rt);
    let options = rt.elements().iter().filter(|e| e.role == "option").count();
    assert!(options > 0);
    assert_eq!(under(&rt, "/option-"), options);

    let mut rt = app(machine(Hub::Input), (1040.0, 1600.0));
    press(&mut rt, "input.caps_lock-trigger");
    settle(&mut rt);
    assert!(rt.state.overlay.is_some());
    assert_eq!(under(&rt, "/option-") + under(&rt, "input.caps_lock-trigger"), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Whatever was in use while the page is open stays in sight to go back to, and no card moves when
/// one is chosen.
#[test]
fn the_last_wallpaper_stays_in_sight() {
    fn put(s: &mut AppState, count: usize, now: usize) {
        let row = |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": i > 7});
        let rows = (0..count).map(row).collect();
        s.metrics.put(Metric::AppearanceWallpapers, Reading { rows, ..reading(State::Ok, []) });
        s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(format!("/w/{now}.jpg"))));
    }
    let mut rt = app(machine(Hub::Appearance), (1040.0, 2000.0));
    rt.poll = Some(atmos::live::poll);
    let order = |rt: &mut Runtime<AppState>, count, used| {
        put(&mut rt.state, count, used);
        rt.invalidate();
        settle(rt);
        let shown = texts(rt).into_iter().filter_map(|t| t.strip_prefix("Number ")?.parse().ok());
        shown.collect::<Vec<usize>>()
    };
    assert_eq!(order(&mut rt, 9, 8), [8, 0, 1, 2, 3, 4]);
    for chosen in [2, 4, 0, 8] {
        assert_eq!(order(&mut rt, 9, chosen), [8, 0, 1, 2, 3, 4], "{chosen}");
    }
    // One that is added comes first, and the one from before is still there, also when it was the
    // last that had room.
    assert_eq!(order(&mut rt, 9, 4), [8, 0, 1, 2, 3, 4]);
    let added = order(&mut rt, 10, 9);
    assert!(added[0] == 9 && added.len() == 6 && [4, 8].iter().all(|used| added.contains(used)), "{added:?}");
    assert_eq!(order(&mut rt, 10, 4), added);
    assert_eq!(order(&mut rt, 10, 8), added);
    // However many there were, the one in use shows.
    for used in 0..10 {
        let shown = order(&mut rt, 10, used);
        assert!(shown.len() == 6 && shown.contains(&used), "{used}: {shown:?}");
    }
    // Next time only the one in use comes first.
    rt.state.open(Hub::Sound);
    rt.invalidate();
    settle(&mut rt);
    rt.state.open(Hub::Appearance);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(order(&mut rt, 10, 9), [9, 0, 1, 2, 3, 4]);
}

/// Names in a short menu wrap, and one without spaces doesn't lie over the next.
#[test]
fn a_long_word_breaks_in_a_menu() {
    let names = ["A".repeat(120), "many words ".repeat(12), "Short".into()];
    let mut rt = app(choices(&names, "Short"), (560.0, 700.0));
    press(&mut rt, "system.timezone-trigger");
    let mut below = 0.0;
    for name in &names {
        let of = |end: &str| {
            let end = format!("/option-{name}{end}");
            rt.elements().into_iter().find(|e| e.path.ends_with(&end)).unwrap().rect
        };
        let ([_, y, _, h], [_, name_y, _, name_h]) = (of(""), of(&format!("/what/option-{name} name")));
        assert!(y >= below, "an option lies over another");
        assert!(name_y >= y && name_y + name_h <= y + h, "a name of {name_h} is in an option of {h}");
        below = y + h;
    }
}

/// The menu of the service has the letters of all other menus, and lines from side to side.
#[test]
fn the_service_menu_looks_like_the_others() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    press(&mut rt, "live");
    let all = rt.elements();
    let names: Vec<_> =
        all.iter().filter(|e| e.path.contains("/service-menu/items/") && e.path.ends_with("/name")).collect();
    assert_eq!(names.len(), 3);
    // The first fills the room beside its switch.
    assert_eq!(names[0].rect[3], names[1].rect[3]);
    for name in &names[1..] {
        let needs = rune::text::advance(name.text.as_deref().unwrap(), atmos::theme::type_::LABEL);
        assert!((name.rect[2] - needs).abs() < 1.5, "{:?} is {} wide, not {needs}", name.text, name.rect[2]);
    }
    let menu = rect_of(&rt, "/service-menu");
    for edge in ["/service-menu/head-edge", "/service-menu/items/edge"] {
        let line = rect_of(&rt, edge);
        assert!((line[0] - menu[0]).abs() < 1.1 && (line[2] - menu[2]).abs() < 2.1, "{edge}: {line:?} in {menu:?}");
    }
}

/// Pickers are as wide as a slider with its value, whatever is chosen: below each other they line up, and
/// none changes its size with what is chosen. So is what stands for one that is being read.
#[test]
fn pickers_line_up_with_each_other_and_with_sliders() {
    for size in [(1040.0, 3000.0), (560.0, 3000.0)] {
        for hub in [Hub::Displays, Hub::Workspaces, Hub::Defaults, Hub::Sound, Hub::Appearance, Hub::Input] {
            let edges = |rt: &Runtime<AppState>, ends: &str| {
                let all = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|key| key.ends_with(ends)));
                all.map(|e| [e.rect[0], e.rect[0] + e.rect[2]].map(f32::round)).collect::<Vec<_>>()
            };
            // There is nothing to choose for workspaces with a single display.
            let s = if hub == Hub::Workspaces { with_another_display(hub) } else { machine(hub) };
            let rt = app(s, size);
            let pickers = edges(&rt, "-trigger");
            assert!(!pickers.is_empty(), "{hub:?}");
            assert!(pickers.iter().all(|at| *at == pickers[0]), "{hub:?} {size:?}: {pickers:?}");
            if matches!(hub, Hub::Displays | Hub::Sound | Hub::Appearance | Hub::Input) {
                let sliders = edges(&rt, "-slider");
                assert!(sliders.iter().any(|at| at[0] == pickers[0][0]), "{hub:?} {size:?}: {sliders:?} {pickers:?}");
            }
        }
    }
    // The accent colors begin where the menus of the page do.
    let rt = app(machine(Hub::Appearance), (1040.0, 3000.0));
    let dot = rt.elements().into_iter().find(|e| e.path.contains("/accent-blue") && e.path.ends_with("/dot")).unwrap();
    assert_eq!(dot.rect[0], rect_of(&rt, "/appearance.font-trigger")[0]);
    // Nor is an open menu narrower than its button, whether it can be searched or not.
    for (hub, key) in [(Hub::Defaults, "defaults.agent"), (Hub::System, "system.timezone")] {
        for size in [(1040.0, 1400.0), (560.0, 1400.0)] {
            let mut rt = app(machine(hub), size);
            press(&mut rt, &format!("{key}-trigger"));
            let [button, menu] = ["trigger", "menu"].map(|of| rect_of(&rt, &format!("{key}-{of}")));
            assert!(menu[0] <= button[0] + 0.5, "{key} {size:?}: {menu:?} {button:?}");
            assert!((menu[0] + menu[2] - button[0] - button[2]).abs() < 0.5, "{key} {size:?}: {menu:?} {button:?}");
        }
    }
    // The chosen option stands below what the button says, in the same letters, and its mark below the arrow.
    for (hub, key) in [(Hub::Defaults, "defaults.agent"), (Hub::Bar, "bar.position"), (Hub::System, "system.formats")] {
        let mut rt = app(machine(hub), (560.0, 1400.0));
        press(&mut rt, &format!("{key}-trigger"));
        let elements = rt.elements();
        let at = |within: &str, end: &str| {
            let e = elements.iter().find(|e| e.path.contains(within) && e.path.ends_with(end));
            e.unwrap_or_else(|| panic!("{key}: {within} {end}")).rect
        };
        let trigger = format!("/{key}-trigger");
        let value = rt.state.metrics.text(Metric::ALL.iter().copied().find(|m| m.name() == key).unwrap()).unwrap();
        let option = format!("/option-{value}");
        let ([x, _, _, h], [a, _, _, b]) = (at(&trigger, " now"), at(&option, " name"));
        assert_eq!((x, h), (a, b), "{key}");
        assert_eq!(at(&trigger, "/chevron")[0], at(&option, "/check")[0], "{key}");
    }
    // Nor are choices side by side of another width, and none of their names touches its ends.

    for hub in [Hub::Bar, Hub::Windows, Hub::Input, Hub::Capture, Hub::Power] {
        let rt = app(machine(hub), (1040.0, 3000.0));
        let elements = rt.elements();
        let of = |role: &str| elements.iter().filter(|e| e.role == role).map(|e| e.rect).collect::<Vec<_>>();
        let groups = of("radiogroup");
        assert!(!groups.is_empty(), "{hub:?}");
        for group in &groups {
            assert_eq!((group[0], group[2]), (groups[0][0], 254.0), "{hub:?}");
            let inside = |at: &&[f32; 4]| at[1] >= group[1] && at[1] < group[1] + group[3];
            let ends = of("radio").iter().filter(inside).map(|at| at[0] + at[2]).fold(0.0, f32::max);
            assert_eq!(ends, group[0] + group[2] - 2.0, "{hub:?}");
        }
        for radio in elements.iter().filter(|e| e.role == "radio") {
            let name = radio.label.clone().unwrap_or_default();
            let room = radio.rect[2] - rune::text::advance(&name, atmos::theme::type_::LABEL);
            assert!(room >= 16.0, "{name}: {room}");
        }
    }
    let rt = app(AppState { active_hub: Hub::System, ..AppState::default() }, (1040.0, 1400.0));
    let width = |rt: &Runtime<AppState>, end: &str| {
        rt.elements().into_iter().find(|e| e.path.contains("system.timezone") && e.path.ends_with(end)).unwrap().rect[2]
    };
    assert_eq!(width(&rt, "/reading"), width(&app(machine(Hub::System), (1040.0, 1400.0)), "-trigger"));
}

/// The button of an open menu looks as it does under the pointer, or nothing would tell whose menu it is.
#[test]
fn the_button_of_an_open_menu_stays_lit() {
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    let fill = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).fill
    };
    let first = rt.elements().into_iter().find(|e| e.role == "combobox").and_then(|e| e.key).unwrap();
    for trigger in ["page-menu", "live", &first] {
        let before = fill(&rt, trigger);
        press(&mut rt, trigger);
        settle(&mut rt);
        assert_ne!(fill(&rt, trigger), before, "{trigger} is as if it were closed");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert_eq!(fill(&rt, trigger), before, "{trigger} stays lit");
    }
}

/// A menu that is searched can tell more of its options on a second line. All of them are as high then, also one
/// that has nothing more to tell, or those further down would not be where they are looked for.
#[test]
fn an_option_tells_more_below_its_name() {
    use atmos::metrics::Offered;
    let mut s = machine(Hub::System);
    let mut formats = s.metrics.get(Metric::SystemFormats).clone();
    let about = |i: usize| if i == 0 { String::new() } else { format!("{i}/11/2026 14:30") };
    let option = |i: usize| Offered { about: about(i), ..Offered::new(format!("o{i}"), format!("Format {i}")) };
    formats.options = (0..30).map(option).collect();
    s.metrics.put(Metric::SystemFormats, formats);
    let mut rt = app(s, (1040.0, 1600.0));
    press(&mut rt, "system.formats-trigger");
    settle(&mut rt);
    let boxes: Vec<_> = (0..4).map(|i| rect_of(&rt, &format!("/option-o{i}"))).collect();
    for pair in boxes.windows(2) {
        assert!(pair[0][3] == pair[1][3] && pair[0][3] > 40.0, "{pair:?}");
        assert!(pair[1][1] >= pair[0][1] + pair[0][3], "{pair:?}");
    }
    let [_, y, _, h] = rect_of(&rt, "/option-o2");
    let [_, top, _, high] = rect_of(&rt, "/option-o2/what/words/about");
    assert!(top > y && top + high <= y + h, "it is in its option");
    // Whoever can't see it hears it.
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Format 2" && node["description"] == "2/11/2026 14:30"));
    // The arrows still show the option that they lead to.
    for _ in 0..20 {
        key(&mut rt, Key::Down);
    }
    settle(&mut rt);
    let [_, y, _, h] = rect_of(&rt, "/option-o20");
    let [_, from, _, room] = rect_of(&rt, "/listbox");
    assert!(y >= from && y + h <= from + room, "{y} {h} in {from} {room}");
}

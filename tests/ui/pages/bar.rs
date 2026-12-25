//! The bar and the dock.

use crate::{announced, app, asked, key, machine, plain, press, reading, rect_of, settle, single, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Where the dock is and what it looks like doesn't matter while it is never shown. Both can still be set.
#[test]
fn a_dock_that_is_never_shown_says_so() {
    let said = |shown: &str| {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::DockVisibility, single(State::Ok, Value::Text(shown.into())));
        let rt = app(s, (1040.0, 2000.0));
        let all = rt.elements();
        let says = |e: &&rune::ElementInfo| e.text.as_deref().is_some_and(|t| plain(t).contains("dock is never shown"));
        all.iter().filter(says).count()
    };
    assert_eq!(["always", "first-app", "hidden", "off"].map(said), [0, 0, 0, 2]);
}

/// Nothing is seen of what a hidden bar looks like. What is for a bar on another side says that instead, and the
/// side still counts: panels that are opened with a shortcut appear there.
#[test]
fn a_hidden_bar_says_so() {
    let said = |visible: bool, side: &str| {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::BarVisible, single(State::Ok, Value::Flag(visible)));
        s.metrics.put(Metric::BarPosition, single(State::Ok, Value::Text(side.into())));
        let rt = app(s, (1040.0, 2000.0));
        let says = |e: &rune::ElementInfo| {
            e.text.as_deref().is_some_and(|t| plain(t) == "Not visible while the bar is hidden.")
        };
        let at: Vec<_> = rt.elements().into_iter().filter(says).map(|e| e.path).collect();
        let of = |metric: &&str| at.iter().any(|path| path.contains(&format!("/{metric}/")));
        let all = ["bar.position", "bar.background", "bar.height", "bar.width", "bar.clock", "bar.clock_side"];
        all.into_iter().filter(of).collect::<Vec<_>>()
    };
    assert!(said(true, "top").is_empty());
    assert_eq!(said(false, "top"), ["bar.background", "bar.height", "bar.clock"]);
    assert_eq!(said(false, "left"), ["bar.background", "bar.width", "bar.clock_side"]);
}

/// The clock has one format for a bar along the screen and one for a bar on its side. The one that isn't
/// used says so.
#[test]
fn the_clock_of_the_other_kind_of_bar_says_so() {
    let said = |side: &str| {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::BarPosition, single(State::Ok, Value::Text(side.into())));
        let rt = app(s, (1040.0, 2000.0));
        let hint = |key: &str| {
            let of = |e: &rune::ElementInfo| e.path.contains(&format!("/{key}/")) && e.text.is_some();
            let mut texts = rt.elements().into_iter().filter(of).filter_map(|e| e.text);
            texts.any(|text| plain(&text).starts_with("Only used"))
        };
        [hint("bar.clock"), hint("bar.clock_side")]
    };
    assert_eq!(
        ["top", "bottom", "left", "right"].map(said),
        [[false, true], [false, true], [true, false], [true, false]]
    );
}

/// Apps are added to the dock and removed from it on the Bar page. One that comes back has its old place.
#[test]
fn apps_of_the_dock_are_chosen() {
    let mut s = machine(Hub::Bar);
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let app = |id: &str, name: &str| json!({"id": id, "name": name, "comment": "", "source": "", "icon": "", "at_login": false});
    s.metrics.put(
        Metric::AppsInstalled,
        table(json!([app("firefox", "Firefox"), app("folio", "Folio"), app("foot", "Foot")])),
    );
    s.metrics.put(Metric::DockPinned, table(json!([{"id": "folio"}, {"id": "gone"}, {"id": "foot"}])));
    let mut rt = self::app(s, (1040.0, 2400.0));
    let row = |rt: &Runtime<AppState>, id: &str| {
        let texts = rt.elements().into_iter().filter(|e| e.path.contains(&format!("/list dock.pinned {id}/")));
        texts.filter_map(|e| e.text).map(|t| plain(&t)).collect::<Vec<_>>()
    };
    assert_eq!(row(&rt, "folio"), ["Folio", "Remove"]);
    assert_eq!(row(&rt, "gone"), ["gone", "Not an installed app", "Remove"]);
    // The preview has them, and the button of all apps before them.
    assert_eq!(rt.elements().iter().filter(|e| e.path.contains("/shelf/app-")).count(), 4);

    press(&mut rt, "list dock.pinned foot button 0");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "dock.unpin", "value": {"id": "foot"}}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt)["value"], json!({"id": "foot", "at": 2}));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.tell(1.0);
    assert_eq!(rt.state.toasts.last().unwrap().text, "Foot is in the dock again");

    // Only those that aren't there yet are offered.
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list dock.pinned add App-trigger");
    assert!(rt.find("option-firefox").is_some() && rt.find("option-folio").is_none());
    // More than a few have a search, and icons all the same.
    let many: Vec<_> = (0..30).map(|i| app(&format!("app{i}"), &format!("App {i}"))).collect();
    let icon = json!({"id": "firefox", "name": "Firefox", "comment": "", "source": "", "icon": "/none.png", "at_login": false});
    rt.state.metrics.put(Metric::AppsInstalled, table(json!([vec![icon], many].concat())));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.elements().iter().any(|e| e.path.contains("option-firefox/") && e.path.ends_with("/icon")));
    press(&mut rt, "option-firefox");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "dock.pin", "value": {"id": "firefox"}}));
}

/// The apps of the dock are dragged to their places by their icons, or moved by the keyboard or from their menus. They
/// are there at once, also after several moves, and undo puts them back.
#[test]
fn apps_of_the_dock_are_moved() {
    let mut s = machine(Hub::Bar);
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let ids = ["folio", "foot", "maps", "notes"];
    let app = |id: &&str| json!({"id": id, "name": id, "comment": "", "source": "", "icon": "", "at_login": false});
    // One is not there any more, which its row says in a second line.
    let there = ids.iter().filter(|id| **id != "maps").map(app);
    s.metrics.put(Metric::AppsInstalled, table(json!(there.collect::<Vec<_>>())));
    let pinned = |ids: &[&str]| table(json!(ids.iter().map(|id| json!({"id": id})).collect::<Vec<_>>()));
    s.metrics.put(Metric::DockPinned, pinned(&ids));
    let mut rt = self::app(s, (1040.0, 2400.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let y = |rt: &Runtime<AppState>, id: &str| rect_of(rt, &format!("/list dock.pinned {id}"))[1];
    let order = |rt: &Runtime<AppState>| {
        let mut all = ids;
        all.sort_by(|a, b| y(rt, a).total_cmp(&y(rt, b)));
        all
    };
    let done = |rt: &mut Runtime<AppState>, n: u32, how: Result<String, String>| {
        rt.state.metrics.answer(1_000_000 + n, how);
        rt.invalidate();
        settle(rt);
    };
    assert_eq!(order(&rt), ids);
    let first = y(&rt, "folio");
    let [x, top, w, h] = rect_of(&rt, "/list dock.pinned folio/icon");
    let (x, from) = (x + w / 2.0, top + h / 2.0);
    let drag = |rt: &mut Runtime<AppState>, by: f32| {
        rt.pointer_move(x, from);
        rt.pointer_down(x, from);
        for step in 1..=10 {
            rt.pointer_move(x, from + by * step as f32 / 10.0);
            rt.frame(1.0 / 60.0);
        }
    };
    drag(&mut rt, 110.0);
    assert!((y(&rt, "folio") - first - 110.0).abs() < 1.0, "it isn't where the pointer is");
    settle(&mut rt);
    // The line below each is where the row ends, though they aren't all as high.
    let lines = rt.elements().into_iter().filter(|e| e.path.contains("section-5/") && e.path.contains("/sep-"));
    let lines: Vec<_> = lines.map(|e| e.rect[1]).collect();
    for id in ["foot", "maps"] {
        let [_, y, _, h] = rect_of(&rt, &format!("/list dock.pinned {id}"));
        assert!(lines.iter().any(|line| (line - y - h).abs() < 1.0), "{id}: {lines:?}, {}", y + h);
    }
    rt.pointer_up(x, from + 110.0);
    settle(&mut rt);
    let moved = |id: &str, at: usize| json!({"op": "actions.run", "key": "dock.move", "value": {"id": id, "at": at}});
    assert_eq!(asked(&mut rt), moved("folio", 2));
    assert_eq!(order(&rt), ["foot", "maps", "folio", "notes"]);
    assert!((y(&rt, "foot") - first).abs() < 1.0, "the places stay the same");

    // From its menu, before the first is done.
    let [x, top, w, h] = rect_of(&rt, "/list dock.pinned foot");
    rt.secondary_down(x + w / 2.0, top + h / 2.0);
    rt.secondary_up(x + w / 2.0, top + h / 2.0);
    settle(&mut rt);
    let words = texts(&rt);
    assert!(["Move up", "Move down", "Copy name"].iter().all(|does| words.iter().any(|w| plain(w) == *does)));
    let down =
        rt.elements().into_iter().find(|e| e.text.as_deref().map(plain).as_deref() == Some("Move down")).unwrap();
    let [x, top, w, h] = down.rect;
    rt.pointer_move(x + w / 2.0, top + h / 2.0);
    rt.pointer_down(x + w / 2.0, top + h / 2.0);
    rt.pointer_up(x + w / 2.0, top + h / 2.0);
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);
    assert_eq!(asked(&mut rt), moved("foot", 1));
    done(&mut rt, 1, Ok(String::new()));
    done(&mut rt, 2, Ok(String::new()));
    rt.state.metrics.put(Metric::DockPinned, pinned(&["maps", "foot", "folio", "notes"]));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);

    // The last one goes no further, and one that is only pressed stays.
    let [x, top, w, h] = rect_of(&rt, "/list dock.pinned maps/icon");
    rt.pointer_move(x + w / 2.0, top + h / 2.0);
    rt.pointer_down(x + w / 2.0, top + h / 2.0);
    rt.pointer_up(x + w / 2.0, top + h / 2.0);
    settle(&mut rt);
    let alt = Mods { alt: true, ..Mods::default() };
    let held = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.contains("dock.pinned notes"));
    for _ in 0..200 {
        if !held(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(held(&rt));
    rt.key(KeyEvent { key: Key::Down, mods: alt });
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);
    rt.key(KeyEvent { key: Key::Up, mods: alt });
    settle(&mut rt);
    assert_eq!(order(&rt), ["maps", "foot", "notes", "folio"]);
    assert!(announced(&rt).contains(&"notes, 3 of 4".to_string()));

    assert_eq!(asked(&mut rt), moved("notes", 2));

    // It didn't work: it is where it was, and says why.
    done(&mut rt, 3, Err("Omarchy didn't answer".into()));
    assert_eq!(order(&rt), ["maps", "foot", "folio", "notes"]);
    assert!(texts(&rt).iter().any(|text| plain(text).contains("Omarchy didn't answer")));

    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), moved("foot", 0));
}

/// How apps of the dock are moved is said where there are several, and none can be added where there is no dock. The
/// next time the page keeps the room for what there is.
#[test]
fn the_dock_offers_only_what_can_be_done() {
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let none = Reading { reason: Some("there is no dock".into()), ..reading(State::Unavailable, []) };
    let pinned = |ids: &[&str]| table(json!(ids.iter().map(|id| json!({"id": id})).collect::<Vec<_>>()));
    for (now, moves, adds) in [
        (pinned(&[]), false, true),
        (pinned(&["a"]), false, true),
        (pinned(&["a", "b"]), true, true),
        (none, false, false),
    ] {
        let mut s = machine(Hub::Bar);
        s.metrics.put(Metric::AppsInstalled, table(json!([])));
        s.metrics.put(Metric::DockPinned, now);
        let mut rt = app(s, (1040.0, 2400.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let has = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|text| plain(text).starts_with(what));
        assert_eq!((has(&rt, "Drag an app"), has(&rt, "Add an app")), (moves, adds));
        rt.state.metrics.put(Metric::DockPinned, reading(State::Pending, []));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(has(&rt, "Drag an app"), moves, "while it is read");
    }
}

/// An app can be added to the dock where all of them are listed, too: from the menu of a right-click. What came of it
/// is told, as nothing on that page shows it.
#[test]
fn an_app_is_added_to_the_dock_from_its_menu() {
    let table =
        |rows: serde_json::Value| Reading { rows: serde_json::from_value(rows).unwrap(), ..reading(State::Ok, []) };
    let mut s = machine(Hub::Applications);
    let firefox = json!({"id": "firefox", "name": "Firefox", "comment": "Browse the web", "source": "", "icon": "", "at_login": false});
    s.metrics.put(Metric::AppsInstalled, table(json!([firefox])));
    s.metrics.put(Metric::DockPinned, table(json!([])));
    let mut rt = app(s, (1040.0, 900.0));
    let menu = |rt: &mut Runtime<AppState>| {
        let [x, y, w, h] = rect_of(rt, "/list apps.installed firefox");
        rt.secondary_down(x + w / 2.0, y + h / 2.0);
        rt.secondary_up(x + w / 2.0, y + h / 2.0);
        settle(rt);
        let all = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/"));
        let all = all.filter(|e| e.path.ends_with("/name") || e.path.contains("/edge"));
        all.map(|e| e.text.map_or("-".into(), |text| plain(&text))).collect::<Vec<_>>()
    };
    assert_eq!(menu(&mut rt), ["Open", "Add shortcut", "-", "Add to the dock", "-", "Copy name", "Copy details"]);
    press(&mut rt, "offer-2");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "dock.pin", "value": {"id": "firefox"}}));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.tell(1.0);
    assert_eq!(rt.state.toasts.last().unwrap().text, "Firefox was added to the dock");

    rt.state.toasts.clear();
    rt.state.metrics.put(Metric::DockPinned, table(json!([{"id": "firefox"}])));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(menu(&mut rt)[3], "Remove from the dock");
    press(&mut rt, "offer-2");
    assert_eq!(asked(&mut rt)["key"], "dock.unpin");
    rt.state.metrics.answer(1_000_002, Err("it was not possible".into()));
    rt.state.tell(2.0);
    assert!(rt.state.toasts.last().unwrap().failed);

    rt.state.toasts.clear();
    rt.state.metrics.put(Metric::DockPinned, reading(State::Unavailable, []));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(menu(&mut rt), ["Open", "Add shortcut", "-", "Copy name", "Copy details"], "there is no dock");
}

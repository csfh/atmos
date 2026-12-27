//! The order of the rows, and that they keep it while they are used.

use crate::{app, frames, key, machine, press, reading, rect_of, settle, spoken, texts};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

/// Programs change places with every reading, but not while the pointer is on them: another one
/// would be under it just as a button is pressed.
#[test]
fn rows_stay_in_place_under_the_pointer() {
    let reading = |at: u64, busy: &[(&str, f64)]| {
        let row = |(name, cpu): &(&str, f64)| json!({"pid": *name, "name": *name, "user": "me", "cpu": *cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = busy.iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": rows})).unwrap()
    };
    let order = |rt: &Runtime<AppState>, names: &[&str]| {
        let mut all: Vec<_> = names.iter().map(|n| (rect_of(rt, &format!("{n} label"))[1], n.to_string())).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    let read = |rt: &mut Runtime<AppState>, table| {
        rt.state.metrics.put(Metric::SystemProcesses, table);
        rt.invalidate();
        settle(rt);
    };
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::SystemProcesses, reading(1, &[("one", 9.0), ("two", 5.0), ("three", 1.0)]));
    let mut rt = app(s, (1040.0, 6000.0));
    assert_eq!(order(&rt, &["one", "two", "three"]), ["one", "two", "three"]);

    let [x, y, w, h] = rect_of(&rt, "two label");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    read(&mut rt, reading(2, &[("new", 30.0), ("three", 20.0), ("two", 5.0), ("one", 1.0)]));
    assert_eq!(order(&rt, &["one", "two", "three", "new"]), ["one", "two", "three", "new"]);
    // One that has ended is gone all the same.
    read(&mut rt, reading(3, &[("three", 20.0), ("two", 5.0)]));
    assert_eq!(order(&rt, &["two", "three"]), ["two", "three"]);

    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert_eq!(order(&rt, &["two", "three"]), ["three", "two"]);

    // Nor while the menu of a row is open, which offers to end it. The pointer is on the menu then.
    let [x, y, w, h] = rect_of(&rt, "two label");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    rt.secondary_down(x + w / 2.0, y + h / 2.0);
    rt.secondary_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    let (x, y) = rt.find("offer-0").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    let before = order(&rt, &["two", "three"]);
    read(&mut rt, reading(4, &[("two", 20.0), ("three", 5.0)]));
    read(&mut rt, reading(5, &[("three", 20.0), ("two", 5.0)]));
    read(&mut rt, reading(6, &[("two", 20.0), ("three", 5.0)]));
    assert_eq!(order(&rt, &["two", "three"]), before);
    press(&mut rt, "edit-scrim");
    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert_eq!(order(&rt, &["two", "three"]), ["two", "three"]);
}

/// On their way to other places rows would lie over each other, and the window would draw all the while.
#[test]
fn rows_change_places_at_once() {
    let reading = |at: usize| {
        let mut all: Vec<_> = (0..40).map(|i| (i, (i * 7 + at * 11) % 40)).collect();
        all.sort_by_key(|(_, busy)| std::cmp::Reverse(*busy));
        let row = |(i, busy)| json!({"pid": format!("p{i}"), "name": format!("p{i}"), "user": "me", "cpu": busy, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = all.into_iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": rows})).unwrap()
    };
    let mut s = machine(Hub::Sentinel);
    s.metrics.put(Metric::SystemProcesses, reading(1));
    let mut rt = app(s, (1040.0, 2600.0));
    let order = |rt: &Runtime<AppState>| {
        let mut all: Vec<_> = rt.elements().into_iter().filter(|e| e.path.ends_with(" label")).collect();
        all.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
        all.into_iter().filter_map(|e| e.text).collect::<Vec<_>>()
    };
    let before = order(&rt);
    rt.update(move |s, tx| {
        s.metrics.put(Metric::SystemProcesses, reading(2));
        tx.animated();
    });
    assert!(frames(&mut rt) <= 1, "they are on their way");
    assert_ne!(order(&rt), before);

    // In any list, one that gets longer or shorter is as long as its card in every frame.
    let mut rt = app(rt.state, (1040.0, 2600.0));
    let fits = |rt: &mut Runtime<AppState>| {
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
            let [_, y, _, h] = rect_of(rt, "list system.processes rows");
            let card = rt.elements().into_iter().find(|e| e.path.ends_with("section-1/body/card-0")).unwrap().rect;
            assert!(y + h <= card[1] + card[3], "{} is below the card", y + h);
        }
        rect_of(rt, "list system.processes rows")[3]
    };
    let short = fits(&mut rt);
    let (x, y) = rt.find("list system.processes more").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert!(fits(&mut rt) > short * 1.9);
    let (x, y) = rt.find("list system.processes").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    "p39".chars().for_each(|c| key(&mut rt, Key::Text(c.into())));
    let one = fits(&mut rt);
    assert!(one < short / 10.0, "{one}");
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    assert!(fits(&mut rt) > short * 1.9);
}

/// The first reading of a page is of a quarter of a second, so its order isn't kept.
#[test]
fn programs_find_their_order_at_the_second_reading() {
    let reading = |at: u64, busy: [f64; 3]| {
        let row = |(name, cpu)| json!({"pid": name, "name": name, "user": "me", "cpu": cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        // As atmosd sends them, the busiest first.
        let mut all: Vec<_> = ["one", "two", "three"].into_iter().zip(busy).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        let rows: Vec<_> = all.into_iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": rows})).unwrap()
    };
    let order = |rt: &Runtime<AppState>| {
        let mut all = ["one", "two", "three"].map(|n| (rect_of(rt, &format!("{n} label"))[1], n));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.map(|(_, name)| name)
    };
    for keys in [false, true] {
        let mut s = machine(Hub::Monitor);
        s.metrics.put(Metric::SystemProcesses, reading(1, [9.0, 5.0, 1.0]));
        let mut rt = app(s, (1040.0, 6000.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let [x, y, w, h] = rect_of(&rt, "two label");
        rt.pointer_move(x + w / 2.0, y + h / 2.0);
        settle(&mut rt);
        if keys {
            rt.state.reach(Some("list system.processes two"));
            assert!(rt.state.still.reached.is_some());
        }
        let mut read = |at, busy| {
            rt.state.metrics.put(Metric::SystemProcesses, reading(at, busy));
            rt.invalidate();
            settle(&mut rt);
            order(&rt)
        };
        let second = read(2, [1.0, 5.0, 9.0]);
        assert_eq!(second, if keys { ["one", "two", "three"] } else { ["three", "two", "one"] });
        // From then on they stay.
        assert_eq!(read(3, [9.0, 5.0, 1.0]), second);
        assert_eq!(read(4, [5.0, 9.0, 1.0]), second);
    }
}

/// A pointer that only happens to be where a page opens holds no rows, and neither do programs stay in an old order
/// under one that rests. As it moves, they stay.
#[test]
fn a_resting_pointer_holds_no_order() {
    let reading = |at: u64, busy: [f64; 2]| {
        let row = |(name, cpu)| json!({"pid": name, "name": name, "user": "me", "cpu": cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let mut all: Vec<_> = ["one", "two"].into_iter().zip(busy).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": all.into_iter().map(row).collect::<Vec<_>>()}))
            .unwrap()
    };
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::SystemProcesses, reading(1, [9.0, 5.0]));
    let mut rt = app(s, (1040.0, 6000.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let [x, y, w, h] = rect_of(&rt, "two label");
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    // The window has only now come under it.
    rt.state.still.pointer_at = None;
    rt.pointer_move(x, y);
    settle(&mut rt);
    let mut at = 1;
    let mut one_first = |rt: &mut Runtime<AppState>, busy| {
        at += 1;
        rt.state.metrics.put(Metric::SystemProcesses, reading(at, busy));
        rt.invalidate();
        settle(rt);
        rect_of(rt, "one label")[1] < rect_of(rt, "two label")[1]
    };
    assert!(rt.state.still.over.is_some());
    let busiest = [[1.0, 9.0], [9.0, 1.0], [1.0, 9.0], [9.0, 1.0]];
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [false, true, false, true]);
    // Now it aims.
    rt.pointer_move(x + 3.0, y);
    settle(&mut rt);
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [true; 4]);
    // And rests.
    let before = std::time::Instant::now() - std::time::Duration::from_secs(11);
    rt.state.still.stirred.set(Some(before));
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [false, true, false, true]);
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [true; 4]);
    // Another page begins anew.
    rt.state.open(Hub::Sentinel);
    assert!(rt.state.still.stirred.get().is_none());
}

/// Nor do they leave the keyboard: a program that calms down would drop out of the first 20 with
/// the focus on its button, and Tab would begin at the top again.
#[test]
fn rows_stay_in_place_under_the_keyboard() {
    let reading = |calm: usize| {
        let mut rows: Vec<_> = (10..50).map(|i| (i, if i == calm { 0.0 } else { 90.0 - i as f64 })).collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1));
        let row = |(i, cpu)| json!({"pid": format!("p{i}"), "name": format!("prog{i}"), "user": "me", "cpu": cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = rows.into_iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    let focus = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).map(|e| e.path.clone());
    let has =
        |rt: &Runtime<AppState>, row: &str| rt.elements().iter().any(|e| e.path.ends_with(&format!(" {row} label")));
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::SystemProcesses, reading(49));
    let mut rt = app(s, (1040.0, 6000.0));
    rt.on_key = Some(atmos::ui::on_key);
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(rt);
    };
    let on = |rt: &Runtime<AppState>, row: &str| focus(rt).is_some_and(|path| path.contains(&format!(" {row} button")));
    for _ in 0..80 {
        tab(&mut rt);
        if on(&rt, "p12") {
            break;
        }
    }
    assert!(on(&rt, "p12"), "{:?}", focus(&rt));
    rt.state.metrics.put(Metric::SystemProcesses, reading(12));
    rt.state.hold_rows();
    rt.invalidate();
    settle(&mut rt);
    assert!(on(&rt, "p12"), "{:?}", focus(&rt));
    tab(&mut rt);
    tab(&mut rt);
    assert!(on(&rt, "p13"), "{:?}", focus(&rt));

    // The pointer takes over, and the list is in order again.
    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert!(!has(&rt, "p12") && has(&rt, "p13"));
}

/// The pointer may be there before the rows are, and new ones come and go while it is.
#[test]
fn rows_that_come_under_the_pointer_stay_there() {
    let mut s = machine(Hub::Monitor);
    let reading = |names: &[&str]| {
        let row = |name: &&str| json!({"pid": *name, "name": *name, "user": "me", "cpu": 1.0, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = names.iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    let list = atmos::pages::of(Hub::Monitor).iter().find(|section| section.title == "Busiest programs");
    s.still.over = list;
    assert!(s.still.over.is_some());
    s.still.stirred.set(Some(std::time::Instant::now()));
    let mut read = |names: &[&str]| {
        s.metrics.put(Metric::SystemProcesses, reading(names));
        s.hold_rows();
        s.still.steady["list system.processes"].join(" ")
    };
    assert_eq!(read(&[]), "");
    assert_eq!(read(&["a", "b"]), "a b");
    assert_eq!(read(&["c", "b", "a"]), "a b c");
    assert_eq!(read(&["d", "c", "a"]), "a c d");
}

/// A long list can be put in another order, which stays as its readings come and the pointer is on it.
#[test]
fn a_list_can_be_sorted_otherwise() {
    let mut s = machine(Hub::Sentinel);
    let row = |i: usize, cpu: f64, memory: f64| json!({"pid": format!("{i}"), "name": format!("prog{i}"), "app": "", "user": "me", "own": true, "cpu": cpu, "memory": memory, "parts": 1, "icon": ""});
    let table = |heavy: usize| {
        let rows: Vec<_> =
            (0..12).map(|i| row(i, 50.0 - i as f64, if i == heavy { 9e9 } else { 1e6 * (i + 1) as f64 })).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    s.metrics.put(Metric::SystemProcesses, table(7));
    let mut rt = app(s, (1040.0, 1600.0));
    let first = |rt: &Runtime<AppState>| texts(rt).into_iter().find(|t| t.starts_with("prog")).unwrap();
    assert_eq!(first(&rt), "prog0");
    // The heading of a column does it, and says so.
    let headings = |rt: &Runtime<AppState>| {
        let names = spoken(rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect::<Vec<_>>();
        names.into_iter().filter(|name| name.to_lowercase().contains("sort")).collect::<Vec<_>>()
    };
    assert_eq!(headings(&rt), ["Programs sorted by Processor", "Sort programs by Memory"]);
    press(&mut rt, "list system.processes order-Memory");
    assert_eq!(headings(&rt), ["Sort programs by Processor", "Programs sorted by Memory"]);
    assert_eq!(first(&rt), "prog7");
    // While the pointer is there no row moves, whatever comes.
    rt.state.metrics.put(Metric::SystemProcesses, table(4));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(first(&rt), "prog7");
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_eq!(first(&rt), "prog4");
    press(&mut rt, "list system.processes order-Processor");
    assert_eq!(first(&rt), "prog0");

    // The largest packages, for a list that is made once for each reading.
    let mut s = machine(Hub::Software);
    let row = |i: usize| json!({"name": format!("prog{i:02}"), "version": "1", "about": "", "size": 1000 * (i % 7), "source": "Package"});
    let rows: Vec<_> = (0..12).map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1600.0));
    assert_eq!(first(&rt), "prog00");
    press(&mut rt, "list software.packages order-Size");
    assert_eq!(first(&rt), "prog06");
}

/// What goes hands the focus on, to what is beside it, so that Tab goes on from there and not from
/// the start of the window.
#[test]
fn what_is_removed_hands_on_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        let has = |node: &Json| node["states"].as_array().is_some_and(|all| all.iter().any(|state| state == "focused"));
        let node = spoken(rt).into_iter().find(|(node, _)| has(node))?.0;
        node["name"].as_str().map(str::to_string)
    };
    /// Has all of them but the one with this name.
    fn put(s: &mut AppState, table: Metric, rows: &[Json], but: &str) {
        let rows = rows.iter().filter(|row| row["name"] != but).map(|row| serde_json::from_value(row.clone()).unwrap());
        s.metrics.put(table, Reading { rows: rows.collect(), ..reading(State::Ok, []) });
    }
    let remove = |hub: Hub, table: Metric, rows: &[Json], button: &str, name: &str| {
        let mut s = machine(hub);
        put(&mut s, table, rows, "");
        let mut rt = app(s, (1040.0, 1400.0));
        press(&mut rt, button);
        press(&mut rt, "dialog-accept");
        put(&mut rt.state, table, rows, name);
        rt.state.metrics.answer(1_000_001, Ok(Default::default()));
        rt.invalidate();
        settle(&mut rt);
        focused(&rt)
    };
    let variable = |name: &str| json!({"name": name, "value": "1", "mine": true, "secret": false});
    let variables = ["A", "B", "C"].map(variable);
    for (gone, then) in [("A", "Change: B"), ("B", "Change: C"), ("C", "Change: B")] {
        let button = format!("list environment.variables {gone} › Remove");
        let next = remove(Hub::Environment, Metric::EnvironmentVariables, &variables, &button, gone);
        assert_eq!((gone, next.as_deref()), (gone, Some(then)));
    }
    // Without another, it is the page.
    let button = "list environment.variables A › Remove";
    let next = remove(Hub::Environment, Metric::EnvironmentVariables, &variables[..1], button, "A");
    assert_eq!(next.as_deref(), Some("Add a variable"));

    let wallpaper =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": true});
    let wallpapers: Vec<_> = (0..3).map(wallpaper).collect();
    for (gone, then) in [(0, "Number 1"), (1, "Number 2"), (2, "Number 1")] {
        let (button, name) = (format!("wallpaper-∕w∕{gone}.jpg remove"), format!("Number {gone}"));
        let next = remove(Hub::Appearance, Metric::AppearanceWallpapers, &wallpapers, &button, &name);
        assert_eq!((gone, next.as_deref()), (gone, Some(then)));
    }

    // A page that is no favorite any more stays listed for now, and so does the focus.
    let mut s = machine(Hub::Home);
    s.toggle_favorite(Hub::Disks);
    s.open(Hub::Favorites);
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, "star-disks");
    assert_eq!(focused(&rt).as_deref(), Some("Add to Favorites: Disks"));
}

/// A hook that is switched stays in its place and keeps the keyboard, though its file has another name then.
#[test]
fn a_hook_stays_where_it_is() {
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    let put = |rt: &mut Runtime<AppState>, files: [&str; 2]| {
        let row = |file: &&str| {
            let name = file.trim_end_matches(".sample");
            json!({"path": file, "name": name, "title": name, "event": "theme-set", "on": name == *file})
        };
        let rows: Vec<_> = files.iter().map(row).collect();
        rt.state
            .metrics
            .put(Metric::HooksScripts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        rt.invalidate();
        settle(rt);
        let all = rt.elements();
        let switches = all.iter().filter(|e| e.role == "switch" && e.path.contains("list hooks.scripts"));
        switches.map(|e| (e.key.clone(), e.rect, e.focused)).collect::<Vec<_>>()
    };
    let plain = put(&mut rt, ["one.sample", "two"]);
    assert_eq!(plain.len(), 2);
    for _ in 0..40 {
        key(&mut rt, Key::Tab);
        if rt.elements().iter().any(|e| e.focused && e.role == "switch" && e.path.contains("list hooks.scripts")) {
            break;
        }
    }
    let before = put(&mut rt, ["one.sample", "two"]);
    assert!(before[0].2, "the first switch has the keyboard");
    assert_eq!(put(&mut rt, ["one", "two"]), before);
    // Both files of one hook are two rows.
    assert_eq!(put(&mut rt, ["one", "one.sample"]).len(), 2);
}

/// The order is that of the names on the page, not of what systemd calls them.
#[test]
fn services_are_in_the_order_of_their_names() {
    let row = |(name, title, running, failed): (&str, &str, bool, bool)| json!({"name": name, "title": title, "about": "", "state": "running", "running": running, "failed": failed, "at_start": false, "can_enable": false});
    let all = [
        ("app-print\\x2dapplet@autostart.service", "print-applet", true, false),
        ("at-spi-dbus-bus.service", "at-spi-dbus-bus", true, false),
        ("dbus-:1.39-org.a11y.atspi.Registry@0.service", "org.a11y.atspi.Registry", true, false),
        ("dbus-broker.service", "dbus-broker", true, false),
        ("NetworkManager.service", "NetworkManager", true, false),
        ("alsa.service", "alsa", false, false),
        ("zram.service", "zram", false, true),
    ];
    let mut s = machine(Hub::Services);
    for (metric, list) in
        [(Metric::ServicesUser, "list services.user"), (Metric::ServicesSystem, "list services.system")]
    {
        s.metrics.put(metric, Reading { rows: all.map(row).to_vec(), ..reading(State::Ok, []) });
        let entries = atmos::pages::list_of(Hub::Services, list).unwrap().entries(&s);
        let names: Vec<_> = entries.iter().map(|e| e.title.as_str()).collect();
        let want = [
            "zram",
            "at-spi-dbus-bus",
            "dbus-broker",
            "NetworkManager",
            "org.a11y.atspi.Registry",
            "print-applet",
            "alsa",
        ];
        assert_eq!(names, want);
    }
    // By their names alone, once there are enough of them to be sorted.
    let more = ["b", "c", "d", "e"].map(|name| (name, name, name != "c", false));
    s.metrics.put(
        Metric::ServicesUser,
        Reading { rows: all.into_iter().chain(more).map(row).collect(), ..reading(State::Ok, []) },
    );
    let mut rt = app(s, (1040.0, 1600.0));
    press(&mut rt, "list services.user order-Service");
    let entries = atmos::pages::list_of(Hub::Services, "list services.user").unwrap().entries(&rt.state);
    let names: Vec<_> = entries.iter().map(|e| e.title.to_lowercase()).collect();
    assert!(names.is_sorted() && names.len() == 11, "{names:?}");
}

/// What starts at login comes first where the list is sorted by its switches, in the usual order among itself. What
/// has no switch comes last.
#[test]
fn a_list_is_sorted_by_its_switches() {
    let row = |i: usize| json!({"name": format!("prog{i:02}.service"), "title": format!("prog{i:02}"), "about": "", "state": "running", "running": i != 3, "failed": false, "at_start": i % 4 == 3, "can_enable": i % 2 == 1});
    let rows = (0..12).map(row).collect();
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    let names = |rt: &Runtime<AppState>| {
        let entries = atmos::pages::list_of(Hub::Services, "list services.user").unwrap().entries(&rt.state);
        entries.iter().map(|e| e.title.trim_start_matches("prog").parse::<usize>().unwrap()).collect::<Vec<_>>()
    };
    let usual = names(&rt);
    press(&mut rt, "list services.user order-Starts at login");
    assert_eq!(names(&rt), [7, 11, 3, 1, 5, 9, 0, 2, 4, 6, 8, 10]);
    let said: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    for heading in ["Your services sorted by Starts at login", "Sort your services by Status"] {
        assert!(said.iter().any(|name| name == heading), "{heading}: {said:?}");
    }
    assert_eq!(rt.state.order_of(Metric::ServicesUser), 2);
    // Its name stands over the switches, as without a button around it.
    let [x, _, w, _] = rect_of(&rt, "order-Starts at login/Starts at login");
    let [sx, _, sw, _] = rect_of(&rt, "/list services.user prog07.service switch");
    assert!(((x + w) - (sx + sw)).abs() < 4.0, "{x} {w}, {sx} {sw}");
    press(&mut rt, "list services.user order-Status");
    assert_eq!(names(&rt), usual);
}

/// A row that leaves makes room at once, and one that comes has its room. On its way, the row below would lie
/// over it, one name and one switch over the other.
#[test]
fn a_row_that_leaves_is_gone_at_once() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 1600.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let mut read = |names: &[&str]| {
        let row = |name: &&str| json!({"id": name, "name": name, "command": "", "on": true, "icon": ""});
        let rows: Vec<_> = names.iter().map(row).collect();
        rt.update(|s, _| s.metrics.put(Metric::AppsStartup, Reading { rows, ..reading(State::Ok, []) }));
        let drawn = |rt: &Runtime<AppState>| {
            // Without the dot at the top, which beats all the time.
            let all = rt.instances.iter().filter(|i| i.rect[1] > 60.0);
            all.map(|i| (i.rect.map(f32::round), i.fill.map(|v| (v * 50.0).round()))).collect::<Vec<_>>()
        };
        // Whether anything moved is known with the first frame, and what is in sight with the second.
        (0..2).for_each(|_| _ = rt.frame(1.0 / 60.0));
        let at_once = drawn(&rt);
        settle(&mut rt);
        assert_eq!(at_once.len(), drawn(&rt).len(), "{names:?}");
        assert_eq!(at_once, drawn(&rt), "{names:?}");
        rect_of(&rt, "list apps.startup Tray")[1]
    };
    read(&["Keyring", "Notes", "Tray"]);
    // The next reading isn't what a placeholder stood for.
    let below = read(&["Keyring", "Notes", "Tray"]);
    let above = read(&["Keyring", "Tray"]);
    assert!(above < below - 30.0, "{above} {below}");
    assert_eq!(read(&["Keyring", "Notes", "Tray"]), below);
    assert!(read(&["Tray", "Keyring", "Notes"]) < above);
}

/// The programs that crash most stand first. A long list can also go by their names, or by which are silent.
#[test]
fn crashed_programs_are_sorted_by_their_columns() {
    let rows: Vec<_> = (0..12)
        .map(|n| json!({"name": format!("p{:02}", 11 - n), "path": "", "times": (n * 5 % 12) as f64, "notify": n != 3}))
        .collect();
    let mut s = machine(Hub::Diagnostics);
    s.metrics.put(
        Metric::DiagnosticsCrashes,
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap(),
    );
    let mut rt = app(s, (1040.0, 3000.0));
    let first = |rt: &Runtime<AppState>| {
        let top = |n: &usize| rect_of(rt, &format!("/list diagnostics.crashes p{n:02}"))[1];
        (0..12).min_by(|a, b| top(a).total_cmp(&top(b))).unwrap()
    };
    // 7 × 5 is 11 more than two dozen.
    assert_eq!(first(&rt), 11 - 7);
    for (head, is) in [("Program", 0), ("Notify", 11 - 7), ("Crashes", 11 - 7)] {
        press(&mut rt, &format!("list diagnostics.crashes order-{head}"));
        assert_eq!(first(&rt), is, "{head}");
    }
    // The name of a column ends where its values do.
    let right = |rt: &Runtime<AppState>, what: &str| {
        let words = rt.elements().into_iter().filter(|e| e.text.as_deref().is_some_and(|t| crate::plain(t) == what));
        words.map(|e| e.rect[0] + e.rect[2]).fold(0.0, f32::max)
    };
    let (head, value) = (right(&rt, "Crashes"), right(&rt, "11 crashes"));
    assert!((head - value).abs() < 16.0, "{head}, {value}");
}

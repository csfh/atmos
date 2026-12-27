//! Where a result leads.

use crate::{app, key, machine, press, reading, rect_of, settle, texts, unread, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::pages::Found;
use atmos::state::{Landing, Ringed};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Whatever search leads to is there on its page.
#[test]
fn what_search_finds_is_on_its_page() {
    for query in ["accent", "palette", "cpu", "wifi", "avatar", "uninstall", "gpu", "resolution", "rotate"] {
        for found in atmos::pages::find(query) {
            let Some(row) = found.place().map(|key| key.replace('/', "∕")) else { continue };
            let rt = app(machine(found.hub), (1040.0, 900.0));
            let there = rt.elements().iter().any(|e| e.path.ends_with(&format!("/{row}")));
            assert!(there, "{query}: {:?} has no {row}", found.hub);
        }
    }
}

/// And to what they had searched a list for. A page that is opened anew has none of it.
#[test]
fn going_back_leads_to_the_search_in_a_list() {
    let list = "list software.packages";
    let row = |i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"});
    let rows: Vec<_> = (0..300).map(row).collect();
    let packages: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    let mut s = machine(Hub::Software);
    s.metrics.put(Metric::SoftwarePackages, packages.clone());
    let mut rt = app(s, (1040.0, 1000.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).contains(&what.into());

    press(&mut rt, list);
    write(&mut rt, "package-29");
    settle(&mut rt);
    assert!(says(&rt, "11 of 300"));
    press(&mut rt, "nav-sound");
    assert!(rt.state.form.fields.is_empty());
    press(&mut rt, "back");
    rt.state.metrics.put(Metric::SoftwarePackages, packages.clone());
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "11 of 300") && says(&rt, "package-29"));
    assert!(!rt.state.form.fields[list].focused, "the keyboard is not in it");
    // It is taken back like any other.
    press(&mut rt, "clear");
    assert!(!says(&rt, "11 of 300"));

    write(&mut rt, "package-29");
    press(&mut rt, "nav-sound");
    press(&mut rt, "nav-software");
    assert_eq!(rt.state.typed(list), "");
}

/// A page opened for one of its rows ends up at it, also when the lists above come only afterwards.
#[test]
fn a_page_stays_at_what_it_was_opened_for() {
    let place = |rt: &Runtime<AppState>, row: &str| {
        let on_page = |path: &str| path.contains("/hub-") && path.ends_with(&format!("/{row}"));
        rt.elements().into_iter().find(|e| on_page(&e.path)).map(|e| e.rect[1]).unwrap()
    };
    let opened = |s: AppState, row: &'static str| {
        let mut rt = app(s, (1040.0, 700.0));
        rt.poll = Some(atmos::live::poll);
        rt.update(move |s, _| s.scroll.to = Some(row.into()));
        settle(&mut rt);
        rt
    };
    let read = |rt: &mut Runtime<AppState>, hub: Hub| {
        rt.update(move |s, _| s.metrics = machine(hub).metrics);
        settle(rt);
    };
    let never = || AppState::default().memory;
    for (hub, row) in [
        (Hub::Monitor, "history.collecting"),
        (Hub::Workspaces, "workspaces.back_and_forth"),
        (Hub::Sentinel, "section-2"),
        (Hub::Appearance, "appearance.font"),
    ] {
        let mut rt = opened(unread(hub, never()), row);
        read(&mut rt, hub);
        let (at, end) = (place(&rt, row), 700.0 - 60.0);
        assert!((0.0..end).contains(&at), "{row} is at {at}");
        let page = rt.state.scroll.at.get()[0];
        assert!(page > 0.0, "{row} needs no scrolling");
    }

    // Whoever scrolls meanwhile stays where they are.
    let mut rt = opened(unread(Hub::Monitor, never()), "history.collecting");
    rt.wheel(700.0, 400.0, 2000.0);
    settle(&mut rt);
    let was = rt.state.scroll.at.get()[0];
    read(&mut rt, Hub::Monitor);
    assert_eq!(rt.state.scroll.at.get()[0], was);
    assert_eq!(rt.state.scroll.to, None);
}

/// What search opened can be changed right away with the keyboard, also when it has yet to be read.
#[test]
fn what_search_opens_has_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string())
    };
    let opens = [
        ("inner gaps", Hub::Windows, "windows.gaps_in-slider"),
        ("sys-ok", Hub::Services, "list services.system sys-ok.service button 0"),
        ("latte", Hub::Appearance, "theme-catppuccin-latte"),
        ("dark mode", Hub::Appearance, "appearance.dark"),
        ("orientation portrait", Hub::Displays, "list displays.connected eDP-1 Rotation-trigger"),
    ];
    for (asked, hub, control) in opens {
        for (width, read) in [(1040.0, true), (600.0, true), (1040.0, false), (600.0, false)] {
            // On the page itself, all of it is known already.
            let mut rt = app(machine(if read { hub } else { Hub::Home }), (width, 700.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            let known = machine(hub);
            let put = |rt: &mut Runtime<AppState>, metrics: &[Metric]| {
                for metric in metrics {
                    rt.state.metrics.put(*metric, known.metrics.get(*metric).clone());
                }
                rt.invalidate();
                settle(rt);
            };
            key(&mut rt, Key::Text("/".into()));
            settle(&mut rt);
            put(&mut rt, &atmos::pages::THINGS);
            write(&mut rt, asked);
            let found = rt.state.found()[0].clone();
            assert_eq!(found.hub, hub, "{asked}");
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            if !read {
                // Nothing else on the page has to be there.
                put(&mut rt, &found.metrics());
            }
            assert_eq!(focused(&rt).as_deref(), Some(control), "{asked} at {width}, read before: {read}");
            assert_eq!((&rt.state.arrival.landing, rt.state.search.field.focused), (&Some(Landing::Start), false));
            // Its ring shows once Return is let go, as Rune doesn't show it by itself.
            assert_eq!(rt.state.arrival.ringed, None);
            rt.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() });
            settle(&mut rt);
            assert_eq!(rt.state.arrival.ringed, Some(Ringed::Control(control.into())), "{asked}");
            // It goes with Tab, and when the pointer takes over.
            if read {
                key(&mut rt, Key::Tab);
                rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
                assert_ne!(focused(&rt).as_deref(), Some(control));
            } else {
                rt.pointer_move(300.0, 300.0);
            }
            settle(&mut rt);
            assert_eq!(rt.state.arrival.ringed, None, "{asked}");
        }
    }

    // Of a page it is what is first, with Tab. Escape leaves the focus nowhere.
    for (leaves, there, next) in [(Key::Escape, None, "search"), (Key::Enter, Some("landing"), "bluetooth.powered")] {
        let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "bluetooth");
        key(&mut rt, leaves);
        settle(&mut rt);
        assert_eq!((focused(&rt).as_deref(), rt.state.search.field.focused), (there, false));
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(focused(&rt).as_deref(), Some(next));
    }
}

/// The row that search opened a page for stands out, whatever kind it is.
#[test]
fn what_search_opens_is_marked() {
    use atmos::pages::{Drawing, Item};
    let mut plain = Vec::new();
    for hub in Hub::ALL {
        let mut rt = app(machine(*hub), (1040.0, 700.0));
        let rows = atmos::pages::of(*hub).iter().flat_map(|section| section.items).filter_map(|item| match item {
            Item::Set(metric, ..) | Item::With(metric, ..) => Some(metric.name().to_string()),
            Item::Run(run) => Some(run.call().key()),
            Item::Draw(Drawing::Accents, _) => Some(Metric::AppearanceAccent.name().into()),
            _ => None,
        });
        for key in rows {
            let end = format!("/{}", key.replace('/', "∕"));
            let filled = |rt: &Runtime<AppState>| {
                rt.elements().into_iter().find(|e| e.path.ends_with(&end)).map(|e| format!("{:?}", e.fill))
            };
            // What this machine lacks has no row.
            let Some(before) = filled(&rt) else { continue };
            rt.state.arrival.sought = Some(key.clone());
            rt.invalidate();
            settle(&mut rt);
            if filled(&rt).is_none_or(|now| now == before) {
                plain.push(key);
            }
            rt.state.arrival.sought = None;
            rt.invalidate();
            settle(&mut rt);
        }
    }
    assert!(plain.is_empty(), "{plain:?}");
}

/// What was looked for is marked, and nothing else: the row of what is wrong, or the title of a list
/// that was found as a whole.
#[test]
fn only_what_was_looked_for_is_marked() {
    let marked = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let fill = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).fill;
        let rows = ["nvme0n1", "sda", "sdc"].map(|name| fill(&format!("/list disks.drives {name}")));
        let title = fill("/section-1/heading");
        (rows.map(|row| row != rows[0]), title.a > 0.0, rows[0].a > 0.0)
    };
    // atmosd answers what the page asks for as it opens.
    let answer = |rt: &mut Runtime<AppState>| {
        let all = machine(Hub::Disks);
        for table in [Metric::DisksDrives, Metric::DisksMounted] {
            rt.state.metrics.put(table, all.metrics.get(table).clone());
        }
        rt.invalidate();
        settle(rt);
    };
    let mut rt = app(machine(Hub::Sentinel), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "list diagnostics.problems disk sda show");
    answer(&mut rt);
    assert_eq!(marked(&rt), ([false, true, false], false, false));

    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    rt.on_key = Some(atmos::ui::on_key);
    let words = |rt: &Runtime<AppState>| rect_of(rt, "/section-1/heading");
    let mut plain = app(machine(Hub::Disks), (1040.0, 900.0));
    settle(&mut plain);
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    write(&mut rt, "eject");
    key(&mut rt, Key::Enter);
    answer(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Disks);
    assert_eq!(marked(&rt), ([false, false, false], true, false));
    let (was, now) = (words(&plain), words(&rt));
    assert!((was[0] - 6.0 - now[0]).abs() < 0.6 && now[2] < 80.0, "{was:?} {now:?}");
    // The card below stays where it was.
    let card = |rt: &Runtime<AppState>| rect_of(rt, "/section-1/body");
    assert_eq!(card(&plain), card(&rt));
}

/// Where a list has more than the sidebar tells, a last row leads to all of them, and says how many. The
/// search goes on there, with the mouse and with the keyboard.
#[test]
fn a_group_that_is_cut_leads_to_all() {
    let service = |name: String, about: &str| json!({"name": name, "title": name.trim_end_matches(".service"), "about": about, "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    let mut rows: Vec<_> = (10..22).map(|i| service(format!("cloud-{i}.service"), "")).collect();
    // The list also looks at what is told of them.
    rows.push(service("other.service".into(), "Keeps the cloud tidy"));
    for keyboard in [false, true] {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::ServicesUser, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, "search");
        write(&mut rt, "cloud");
        settle(&mut rt);
        let found = rt.state.found();
        assert_eq!(found.iter().filter(|f| f.is_service() && !f.is_all()).count(), 4);
        let all = found.iter().find(|f| f.is_all()).expect("no way to all");
        assert_eq!(all.name(), "Show all 13");
        // The heading says that these are services, so each only says which.
        let all_texts = texts(&rt);
        assert_eq!(all_texts.iter().filter(|t| *t == "Your services").count(), 5, "{all_texts:?}");
        assert!(!all_texts.iter().any(|t| t.starts_with("Services /")), "{all_texts:?}");
        if keyboard {
            for _ in 0..found.iter().position(Found::is_all).unwrap() {
                key(&mut rt, Key::Down);
            }
            key(&mut rt, Key::Enter);
        } else {
            press(&mut rt, &all.row());
        }
        settle(&mut rt);
        assert_eq!((rt.state.active_hub, rt.state.search.query.as_str()), (Hub::Services, ""));
        assert_eq!(rt.state.typed("list services.user"), "cloud");
        assert!(texts(&rt).contains(&"13 of 13".into()), "{:?}", texts(&rt));
        // More can be typed at once.
        write(&mut rt, "-21");
        assert_eq!(rt.state.typed("list services.user"), "cloud-21", "keyboard: {keyboard}");

        // The second list is far down. What it has is in sight, not only its search.
        rt.state.metrics.put(Metric::ServicesSystem, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        press(&mut rt, "search");
        write(&mut rt, "cloud");
        settle(&mut rt);
        let found = rt.state.found();
        let system = found.iter().rfind(|f| f.is_all()).unwrap();
        assert_eq!(system.section, "System services");
        press(&mut rt, &system.row());
        settle(&mut rt);
        let [_, y, _, h] = rect_of(&rt, "/list services.system cloud-12.service");
        assert!(y > 60.0 && y + h < 900.0, "keyboard: {keyboard}: {y}");

        // With no more than are told there is no such row.
        press(&mut rt, "search");
        write(&mut rt, "cloud-21");
        assert!(!rt.state.found().iter().any(Found::is_all));
    }
}

/// What was looked for is in the middle of the window, with what is around it, unless the page ends
/// before that. What is higher than the window is seen from its start.
#[test]
fn what_was_looked_for_is_in_the_middle() {
    let mut ends = 0;
    for size in [(1040.0, 900.0), (560.0, 420.0)] {
        for (hub, query, end) in [
            (Hub::Windows, "tiling layout", "windows.layout"),
            (Hub::Windows, "blur strength", "windows.blur_size"),
            (Hub::Windows, "inner gaps", "windows.gaps_in"),
        ] {
            let mut rt = app(machine(hub), size);
            rt.poll = Some(atmos::live::poll);
            rt.state.search.query = query.into();
            let found = rt.state.found().into_iter().find(|f| f.key.as_deref() == Some(end)).unwrap();
            rt.update(|s, _| s.go(&found));
            settle(&mut rt);
            let all = rt.elements();
            let [_, top, _, height] = all.iter().find(|e| e.path.ends_with("/page-scroll-windows")).unwrap().rect;
            let [_, y, _, h] = rect_of(&rt, end);
            let (middle, at) = (top + height / 2.0, y + h / 2.0);
            let [scrolled, most] = rt.state.scroll.at.get();
            // Below the middle where there is no more to scroll to, above it where nothing is above.
            let is_end = at > middle && scrolled > most - 1.0 || at < middle && scrolled < 1.0;
            assert!(is_end || (middle - at).abs() < 2.0, "{size:?}, {query}: at {at}, the middle is at {middle}");
            ends += usize::from(is_end);
        }
    }
    assert!(ends <= 3, "{ends} of 6 are at an end");
    let mut rt = app(machine(Hub::Appearance), (1040.0, 420.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.search.query = "theme".into();
    let found = rt.state.found().into_iter().find(|f| f.key.as_deref() == Some("themes")).unwrap();
    rt.update(|s, _| s.go(&found));
    settle(&mut rt);
    let page = rect_of(&rt, "/page-scroll-appearance");
    assert!(rect_of(&rt, "/themes")[1] >= page[1]);
}

/// "Show all 5" below four of them would stand where the fifth has room.
#[test]
fn the_last_one_is_shown_itself() {
    let service = |name: String| json!({"name": name, "title": name.trim_end_matches(".service"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    for (count, own, all) in [(4, 4, None), (5, 5, None), (6, 4, Some("Show all 6"))] {
        let mut rows: Vec<_> = (0..count).map(|i| service(format!("cloud-{i}.service"))).collect();
        rows.extend((0..12).map(|i| service(format!("other-{i}.service"))));
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::ServicesUser, Reading { rows, ..reading(State::Ok, []) });
        s.search.query = "cloud".into();
        let found = s.found();
        let names: Vec<_> = found.iter().filter(|f| f.is_service()).map(|f| f.name().to_string()).collect();
        assert_eq!(names.iter().filter(|name| name.starts_with("cloud-")).count(), own, "{names:?}");
        assert_eq!(names.iter().find(|name| name.starts_with("Show all")).map(String::as_str), all);
        // It leads to its row, and not to the whole list.
        assert!(all.is_some() || !found.iter().any(Found::is_all));
    }
}

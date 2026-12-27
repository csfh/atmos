//! The columns of a list, and the names above them.

use crate::{app, machine, press, reading, settle, spoken, texts, with_another_display};
use atmos::metrics::{Metric, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::{Value as Json, json};

/// The quiet buttons of a list have room around their words that isn't seen. The words line up with
/// the values and buttons of the other rows.
#[test]
fn the_buttons_of_a_list_line_up() {
    let rt = app(machine(Hub::Network), (1040.0, 2000.0));
    let all = rt.elements();
    let end = |tail: &str| {
        let e = all.iter().find(|e| e.path.ends_with(tail)).unwrap_or_else(|| panic!("no {tail}"));
        e.rect[0] + e.rect[2]
    };
    // Only a network that is saved has a menu, and the others keep the room for its button.
    let ends: Vec<_> = all
        .iter()
        .filter(|e| e.path.contains("list network.wifi_networks") && e.path.contains(" button "))
        .filter(|e| e.text.as_deref().is_some_and(|text| ["Connect", "Disconnect"].contains(&text)))
        .map(|e| e.rect[0] + e.rect[2])
        .collect();
    assert!(ends.len() > 2 && ends.iter().all(|x| (x - ends[0]).abs() < 1.0), "{ends:?}");
    let (edge, more) = (end("/network.address value"), end("/list network.wifi_networks Home: attic more/icon"));
    assert!((edge - more).abs() < 2.0, "the dots end at {more}, the values at {edge}");

    let rt = app(machine(Hub::Bluetooth), (1040.0, 2000.0));
    let all = rt.elements();
    let pair = all.iter().find(|e| e.text.as_deref() == Some("Pair")).unwrap().rect;
    let scan = all.iter().find(|e| e.path.ends_with("/bluetooth.scan button")).unwrap().rect;
    assert!((pair[0] + pair[2] - scan[0] - scan[2]).abs() < 1.0, "{pair:?}, {scan:?}");
}

/// Rows that lead to another page line up with those of the lists above them.
#[test]
fn links_line_up_with_lists() {
    let rt = app(machine(Hub::Diagnostics), (1040.0, 2400.0));
    let all = rt.elements();
    let first = |row: &str, end: &str| {
        let found = all.iter().find(|e| e.path.contains(row) && e.path.ends_with(end));
        found.unwrap_or_else(|| panic!("no {end} in {row}")).rect
    };
    let (listed, link) = ("list diagnostics.problems", "open-system");
    let (theirs, ours) = (first(listed, "/icon"), first(link, "/badge"));
    assert_eq!((theirs[0], theirs[2], theirs[3]), (ours[0], ours[2], ours[3]));
    assert_eq!(first(listed, "/labels")[0], first(link, "/labels")[0]);
    assert_eq!(first(listed, "disk sda")[3], first(link, link)[3]);
}

/// The versions in a list are all set in the letters of the page, also one that could be an address.
#[test]
fn versions_in_a_list_look_alike() {
    let versions = ["5.1", "7.3.10", "7.1.2.36", "1.0rc2", "r2921+644251f25"];
    let rows: Vec<Json> = versions
        .iter()
        .map(|v| json!({"name": format!("p{v}"), "version": format!("{v}-1"), "about": "", "size": 1, "source": ""}))
        .collect();
    let mut s = machine(Hub::Software);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let rt = app(s, (1040.0, 1200.0));
    for version in versions {
        let all = rt.elements();
        let shown = all.iter().find(|e| e.text.as_deref() == Some(version)).unwrap_or_else(|| panic!("no {version}"));
        let width = rune::text::advance(version, atmos::theme::type_::HINT);
        assert!((shown.rect[2] - width).abs() < 1.5, "{version} is {} wide, not {width}", shown.rect[2]);
    }
}

/// Numbers that are compared stand below each other, also where a program can't be ended.
#[test]
fn numbers_of_a_list_line_up() {
    let process = |pid: &str, own: bool, cpu: f64, memory: f64| json!({"pid": pid, "name": "some-program-with-a-long-name", "user": "me", "own": own, "cpu": cpu, "memory": memory, "parts": 1, "app": "", "icon": ""});
    // Nothing tells the memory of the last, which is the kernel.
    let rows = [
        process("7", true, 1234.5, 999.0 * 1048576.0),
        process("8", false, 0.0, 7.0),
        process("9", true, 12.5, 1.5e9),
        process("2", false, 8.5, 0.0),
    ];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    for width in [560.0, 760.0, 1040.0] {
        let mut s = machine(Hub::Sentinel);
        s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table.clone()).unwrap());
        let rt = app(s, (width, 3000.0));
        let all = rt.elements();
        let ends = |text: &str| {
            let of =
                all.iter().find(|e| e.text.as_deref() == Some(text)).unwrap_or_else(|| panic!("{width}: no {text}"));
            of.rect[0] + of.rect[2]
        };
        assert!(!all.iter().any(|e| e.text.as_deref() == Some("0 B")), "{width}");
        for column in [&["1234%", "0.0%", "12.5%", "8.5%"][..], &["999 MB", "7 B", "1.4 GB"]] {
            let ends: Vec<f32> = column.iter().map(|text| ends(text)).collect();
            assert!(ends.iter().all(|x| (x - ends[0]).abs() < 0.1), "{width}: {column:?} end at {ends:?}");
        }
    }
}

/// A service that can't be switched on has its buttons where others have theirs, not where their switch is.
#[test]
fn buttons_stand_before_the_place_of_a_switch() {
    for (width, table) in [(560.0, "services.user"), (560.0, "services.system"), (1040.0, "services.user")] {
        let rt = app(machine(Hub::Services), (width, 2000.0));
        let all = rt.elements();
        // Where the last button of each row ends.
        let mut ends = std::collections::BTreeMap::new();
        for e in &all {
            let Some((row, _)) = e.key.as_deref().and_then(|key| key.split_once(" button ")) else { continue };
            if row.starts_with(&format!("list {table}")) {
                let end = ends.entry(row.to_string()).or_insert(0.0_f32);
                *end = end.max(e.rect[0] + e.rect[2]);
            }
        }
        let first = *ends.values().next().expect("there are services");
        assert!(ends.len() >= 3 && ends.values().all(|x| (x - first).abs() < 0.1), "{width}: {ends:?}");
    }
}

/// What services are doing ends at the same edge in every row, whatever can be done with them. Stopping one
/// moves nothing in its row but the buttons.
#[test]
fn the_states_of_services_stand_below_each_other() {
    let row = |name: &str, running: bool, can_enable: bool| {
        json!({"name": format!("{name}.service"), "title": name, "about": "What it does", "state": if running { "running" } else { "dead" },
            "running": running, "failed": false, "at_start": true, "can_enable": can_enable})
    };
    let rows =
        [row("atmosd", true, false), row("both", true, true), row("plain", true, false), row("still", false, true)];
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Services);
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::ServicesUser, serde_json::from_value(table).unwrap());
        let mut rt = app(s, (width, 1200.0));
        if rt.elements().iter().any(|e| e.path.ends_with("list services.user more")) {
            press(&mut rt, "list services.user more");
        }
        let all = rt.elements();
        let ends: Vec<_> = ["atmosd", "both", "plain", "still"]
            .map(|name| {
                let row = format!("{name}.service/control/value-box");
                let e = all.iter().find(|e| e.path.ends_with(&row)).unwrap_or_else(|| panic!("no {name}"));
                e.rect[0] + e.rect[2]
            })
            .into();
        assert!(ends.iter().all(|end| (end - ends[0]).abs() < 1.0), "{ends:?} at {width}");
        // What they are stands over them, and ends where they do.
        let head =
            all.iter().find(|e| e.path.contains("list services.user heads") && e.text.as_deref() == Some("Status"));
        let [x, _, w, _] = head.unwrap().rect;
        assert!((x + w - ends[0]).abs() < 1.0, "the heading ends at {} at {width}", x + w);
    }
}

/// What stands over the switches of a list is what they are called, and is there before the list is read,
/// in the same place. A switch beside "Running" would seem to stop a service.
#[test]
fn switches_have_their_name_above_them() {
    let cases = [
        (Hub::Workspaces, Metric::WorkspacesRules, "Keep open"),
        (Hub::Services, Metric::ServicesUser, "Starts at login"),
        (Hub::Services, Metric::ServicesSystem, "Starts at boot"),
    ];
    for (hub, table, name) in cases {
        for width in [480.0, 560.0, 1040.0] {
            // Beside a picker, a switch is its own.
            let s = if hub == Hub::Workspaces { with_another_display(Hub::Workspaces) } else { machine(hub) };
            let mut rt = app(s, (width, 6000.0));
            rt.poll = Some(atmos::live::poll);
            settle(&mut rt);
            let head = |rt: &Runtime<AppState>| {
                let found = rt.elements().into_iter().find(|e| e.text.as_deref() == Some(name));
                found.unwrap_or_else(|| panic!("no {name}")).rect
            };
            let read = head(&rt);
            let list = format!("list {}", table.name());
            let all = rt.elements();
            let switch = all.iter().find(|e| {
                let key = e.key.as_deref().unwrap_or_default();
                e.role == "switch" && key.starts_with(&list) && key.ends_with(" switch")
            });
            let switch = switch.unwrap_or_else(|| panic!("no switch in {list}"));
            assert!(switch.label.as_deref().unwrap_or_default().starts_with(name), "{:?}", switch.label);
            // They end at the same edge, but for the room to press around the switch.
            let ends = |[x, _, w, _]: [f32; 4]| x + w;
            assert!((ends(read) - ends(switch.rect)).abs() < 4.0 && read[1] < switch.rect[1], "{read:?}");
            // As it is while the list is being read again, in the room that it had.
            rt.state.metrics.put(table, reading(State::Pending, []));
            rt.invalidate();
            settle(&mut rt);
            assert_eq!(head(&rt), read, "{name}, {width}");
        }
    }
}

/// The numbers of a list have their name above them, which ends where they do, with or without buttons
/// after them.
#[test]
fn numbers_have_their_name_above_them() {
    let cases = [
        (Hub::Sentinel, Metric::SystemProcesses, ["Program", "Processor", "Memory"]),
        (Hub::Monitor, Metric::SystemProcesses, ["Program", "Processor", "Memory"]),
        (Hub::Software, Metric::SoftwarePackages, ["Package", "Version", "Size"]),
    ];
    for (hub, table, names) in cases {
        for width in [560.0, 1040.0] {
            let rt = app(machine(hub), (width, 6000.0));
            let all = rt.elements();
            let list = format!("list {}", table.name());
            let ends = |[x, _, w, _]: [f32; 4]| x + w;
            let heads = format!("/{list} heads/");
            let head = |name: &str| {
                let found = all.iter().find(|e| e.path.contains(&heads) && e.text.as_deref() == Some(name));
                found.unwrap_or_else(|| panic!("no {name} in {hub:?}")).rect
            };
            let under = |end: &str| -> Vec<_> {
                let rows = all.iter().filter(|e| e.path.contains(&format!("/{list} ")) && !e.path.contains(&heads));
                rows.filter(|e| e.path.ends_with(end)).map(|e| ends(e.rect)).collect()
            };
            let [_, value, amount] = names.map(head);
            let (values, amounts) = (under("/value-box"), under("/amount-box"));
            assert!(!values.is_empty() && !amounts.is_empty(), "{hub:?}: {values:?}, {amounts:?}");
            let [name, ..] = names.map(head);
            let middle = |[_, y, _, h]: [f32; 4]| y + h / 2.0;
            assert!([value, amount].iter().all(|one| (middle(*one) - middle(name)).abs() < 0.6), "{hub:?} {width}");
            assert!(values.iter().all(|end| (end - ends(value)).abs() < 1.5), "{hub:?} {width}: {value:?}, {values:?}");
            assert!(
                amounts.iter().all(|end| (end - ends(amount)).abs() < 1.5),
                "{hub:?} {width}: {amount:?}, {amounts:?}"
            );
        }
    }
}

/// A switch at the end of a row doesn't say what it is for. Something above it has to, in every list.
#[test]
fn no_list_has_switches_without_a_name() {
    let mut named = 0;
    for &hub in Hub::ALL {
        let s = machine(hub);
        let rt = app(machine(hub), (1040.0, 9000.0));
        for item in atmos::pages::of(hub) {
            for item in item.items {
                let atmos::pages::Item::List(list) = item else { continue };
                let entries = list.entries(&s);
                let switched = |entry: &atmos::pages::Entry| Some((entry.title.clone(), entry.switch.as_ref()?.0));
                let Some((title, what)) = entries.iter().find_map(switched) else { continue };
                // Without a name of its own it is called as its row.
                let what = if what.is_empty() { title } else { what.to_string() };
                let all = texts(&rt);
                assert!(
                    all.iter().any(|text| !text.is_empty() && what.starts_with(text.as_str())),
                    "{hub:?} doesn't say “{what}”"
                );
                named += 1;
            }
        }
    }
    assert!(named >= 6, "{named}");
}

/// What a value is stands over it where it doesn't say so by itself, and over nothing there is nothing.
#[test]
fn values_have_their_name_above_them() {
    let cases = [
        (Hub::Software, Metric::SoftwareUpdates, "Version"),
        (Hub::Drivers, Metric::HardwareGraphics, "Driver"),
        (Hub::Drivers, Metric::DriversFirmware, "Version"),
    ];
    for (hub, table, name) in cases {
        let heads = format!("/list {} heads/", table.name());
        for width in [560.0, 1040.0] {
            let rt = app(machine(hub), (width, 2000.0));
            let all = rt.elements();
            let end = |[x, _, w, _]: [f32; 4]| x + w;
            let head = all.iter().find(|e| e.path.contains(&heads) && e.text.as_deref() == Some(name));
            let head = end(head.unwrap_or_else(|| panic!("no {name} over {table:?}")).rect);
            let rows = all.iter().filter(|e| e.path.contains(&format!("/list {} ", table.name())));
            let values: Vec<_> = rows.filter(|e| e.path.ends_with("/value-box")).map(|e| end(e.rect)).collect();
            assert!(!values.is_empty() && values.iter().all(|value| (value - head).abs() < 1.5), "{table:?} {width}");
        }
        let mut s = machine(hub);
        s.metrics.put(table, reading(State::Ok, []));
        assert!(!app(s, (1040.0, 2000.0)).elements().iter().any(|e| e.path.contains(&heads)), "{table:?}");
    }
}

/// What a row says of a thing isn't closer to its buttons than these are to each other, or it would seem to
/// be one of them.
#[test]
fn a_value_keeps_away_from_the_buttons() {
    let mut seen = std::collections::BTreeSet::new();
    for width in [1040.0, 560.0] {
        for &hub in Hub::ALL {
            let rt = app(machine(hub), (width, 4000.0));
            let mut rows: std::collections::BTreeMap<String, Vec<(f32, f32, bool)>> = Default::default();
            for e in rt.elements().into_iter().filter(|e| e.text.is_some() && e.rect[2] > 0.0) {
                if let Some((row, inside)) = e.path.split_once("/control/") {
                    let button = inside.contains(" button ") && inside.ends_with("/label") || inside.contains(" show/");
                    rows.entry(row.into()).or_default().push((e.rect[0], e.rect[0] + e.rect[2], button));
                }
            }
            for (row, mut texts) in rows {
                texts.sort_by(|a, b| a.0.total_cmp(&b.0));
                for two in texts.windows(2).filter(|two| two[1].2 && !two[0].2) {
                    // Buttons are 24 apart. All is drawn smaller in the narrow window.
                    assert!(two[1].0 - two[0].1 >= 24.0 * 0.9, "{hub:?} {width} {row}: {two:?}");
                    seen.insert(hub.slug());
                }
            }
        }
    }
    for hub in ["sentinel", "software", "services", "disks"] {
        assert!(seen.contains(hub), "{hub} has none: {seen:?}");
    }
}

/// The search looks through the shortcuts of Atmos, too, and the button under the list only brings the desktop's.
/// So their numbers differ, and each says what it counts.
#[test]
fn the_numbers_of_shortcuts_say_what_they_count() {
    let row = |i: usize| json!({"id": format!("row-{i}"), "keys": format!("Super + F{i}"), "does": format!("Thing {i}"), "also": []});
    let rows: Vec<_> = (0..60).map(row).collect();
    let mut s = machine(Hub::Keybindings);
    s.metrics
        .put(Metric::KeysShortcuts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let rt = app(s, (1040.0, 1400.0));
    let all = texts(&rt);
    assert!(all.contains(&"Show all 60 desktop shortcuts".into()), "{all:?}");
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Search all shortcuts"));
}

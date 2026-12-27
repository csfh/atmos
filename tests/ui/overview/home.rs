//! Home.

use crate::{app, asked, key, machine, press, problem, reading, rect_of, settle, single, spoken, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

#[test]
fn home_flips_its_tiles() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    let was = rt.state.metrics.flag(Metric::AudioMuted).unwrap();
    press(&mut rt, "quick audio.muted");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "audio.muted", "value": !was}));
}

/// That nothing is wrong looks like good news, but only if it is known, and only where it is some.
#[test]
fn good_news_has_a_check() {
    let marked = |hub, metric: Metric, state: &str| {
        let mut s = machine(hub);
        let now = json!({"state": state, "at": 1, "rows": [], "reason": if state == "ok" { None } else { Some("no answer") }});
        s.metrics.put(metric, serde_json::from_value(now).unwrap());
        let row = format!("/list {}/check", metric.name());
        app(s, (1040.0, 3000.0)).elements().iter().any(|e| e.path.ends_with(&row))
    };
    for hub in [Hub::Sentinel, Hub::Diagnostics] {
        assert!(marked(hub, Metric::DiagnosticsProblems, "ok"), "{hub:?}");
        assert!(!marked(hub, Metric::DiagnosticsProblems, "failed"), "{hub:?}");
        assert!(!marked(hub, Metric::DiagnosticsProblems, "stale"), "{hub:?}");
    }
    assert!(marked(Hub::Software, Metric::SoftwareUpdates, "ok"));
    assert!(!marked(Hub::Software, Metric::SoftwarePackages, "ok"));
}

/// The load is written alike on Home and on Monitor, and is as wide with every reading.
#[test]
fn the_load_is_written_alike() {
    for (load, said) in [(1.5, "1.50"), (2.0, "2.00"), (0.126, "0.13")] {
        for hub in [Hub::Home, Hub::Monitor] {
            let mut s = machine(hub);
            s.metrics.put(Metric::SystemLoad, single(State::Ok, Value::Number(load)));
            let rt = app(s, (1040.0, 4000.0));
            let there = texts(&rt).iter().any(|t| t.split([' ', ',']).any(|word| word == said));
            assert!(there, "{said} on {}: {:?}", hub.slug(), texts(&rt));
        }
    }
}

/// Home says what Wi-Fi and Bluetooth are connected to, and only while they are on.
#[test]
fn home_says_what_is_connected() {
    let device = |name: &str, on: bool| json!({"address": name, "name": name, "kind": "", "connected": on});
    let home = |on: bool, wifi: Reading, devices: Vec<serde_json::Value>| {
        let mut s = machine(Hub::Home);
        for metric in [Metric::NetworkWifi, Metric::BluetoothPowered] {
            s.metrics.put(metric, single(State::Ok, Value::Flag(on)));
        }
        s.metrics.put(Metric::NetworkWifiName, wifi);
        s.metrics.put(Metric::BluetoothDevices, Reading { rows: devices, ..reading(State::Ok, []) });
        let rt = app(s, (1040.0, 900.0));
        let told = |key: &str| {
            let all = spoken(&rt);
            let node = all.iter().map(|(node, _)| node).find(|n| n["key"] == key).unwrap();
            node["description"].as_str().unwrap_or("").to_string()
        };
        let says = |key: &str| {
            let all = rt.elements();
            let state = all.iter().find(|e| e.path.contains(key) && e.path.contains("/labels/") && e.text.is_some());
            assert_eq!(rect_of(&rt, key)[3], rect_of(&rt, "quick audio.muted")[3], "{key} has another height");
            assert!(state.is_some());
            let words = all.iter().filter(|e| e.path.contains(key) && e.path.contains("/labels/"));
            (words.filter_map(|e| e.text.clone()).next_back().unwrap(), told(key))
        };
        [says("quick network.wifi"), says("quick bluetooth.powered")]
    };
    let attic = || single(State::Ok, Value::Text("Attic".into()));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    let one = vec![device("Headset", true), device("Mouse", false)];
    assert_eq!(home(true, attic(), one.clone()), [pair("Attic", "Attic"), pair("Headset", "Headset")]);
    assert_eq!(home(false, attic(), one), [pair("Off", ""), pair("Off", "")]);
    let two = vec![device("Headset", true), device("Mouse", true)];
    let none = || reading(State::Unavailable, []);
    assert_eq!(home(true, none(), two), [pair("On", ""), pair("2 devices", "2 devices")]);
    assert_eq!(home(true, none(), vec![device("Mouse", false)]), [pair("On", ""), pair("On", "")]);
}

/// Home says how the battery is doing, or on a machine without one how much room there is.
#[test]
fn home_has_the_battery_if_there_is_one() {
    let tile = |charge: Reading, state: &str, time: Option<f64>| {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text("No".into())));
        s.metrics.put(Metric::BatteryCharge, charge);
        s.metrics.put(Metric::BatteryState, single(State::Ok, Value::Text(state.into())));
        let none = || reading(State::Unavailable, []);
        s.metrics.put(Metric::BatteryTimeLeft, time.map_or_else(none, |t| single(State::Ok, Value::Number(t))));
        let rt = app(s, (1040.0, 900.0));
        let all = rt.elements();
        let tile: Vec<_> = all.iter().filter(|e| e.path.contains("/vital-third/")).collect();
        let level = tile.iter().find(|e| e.path.ends_with("/meter/level")).map(|e| e.fill);
        (tile.iter().filter_map(|e| e.text.clone()).collect::<Vec<_>>().join("|").replace('\u{a0}', " "), level)
    };
    let at = |percent: f64| single(State::Ok, Value::Number(percent));
    let (said, fine) = tile(at(81.0), "Discharging", Some(7200.0));
    assert_eq!(said, "Battery|81%|2 h left");
    assert_eq!(tile(at(81.0), "Discharging", None).0, "Battery|81%|On battery");
    assert_eq!(tile(at(60.0), "Charging", Some(3600.0)).0, "Battery|60%|Full in 1 h");
    assert_eq!(tile(at(80.0), "Waiting to charge", None).0, "Battery|80%|Not charging");
    assert_eq!(tile(at(100.0), "Full", None).0, "Battery|100%|Full");
    // It stands out as it runs down, and not once it is plugged in.
    let (low, lowest) = (tile(at(18.0), "Discharging", None).1, tile(at(6.0), "Discharging", None).1);
    assert!(low != fine && lowest != fine && low != lowest);
    assert_eq!(tile(at(6.0), "Charging", None).1, fine);
    let (said, level) = tile(reading(State::Unavailable, []), "Unknown", None);
    assert!(said.starts_with("Disk space|") && level.is_some(), "{said}");
}

/// Without a battery Home says how much room there is on the disk with the home folders, unless the machine should be
/// restarted.
#[test]
fn home_has_the_disk_if_there_is_no_battery() {
    let row = |path: &str, free: f64| json!({"path": path, "title": "System", "device": path, "kind": "btrfs", "size": 1e12, "used": 1e12 - free, "free": free});
    let tile = |disks: Reading, restart: Reading| {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::BatteryCharge, reading(State::Unavailable, []));
        s.metrics.put(Metric::DisksMounted, disks);
        s.metrics.put(Metric::SystemRestartNeeded, restart);
        let rt = app(s, (560.0, 900.0));
        let all = rt.elements();
        let words = all.iter().filter(|e| e.path.contains("/vital-third/")).filter_map(|e| e.text.clone());
        let place = all.iter().find(|e| e.path.ends_with("/vital-third")).unwrap().rect;
        (words.collect::<Vec<_>>().join("|").replace('\u{a0}', " "), place)
    };
    let disks = |rows: Vec<serde_json::Value>| Reading { rows, ..reading(State::Ok, []) };
    let text = |why: &str| single(State::Ok, Value::Text(why.into()));
    let pending = || reading(State::Pending, []);
    let system = || disks(vec![row("/", 585e9), row("/mnt/data", 3e11)]);
    let (said, place) = tile(system(), text("No"));
    assert_eq!(said, "Disk space|585 GB|Free of 1 TB");
    assert_eq!(tile(disks(vec![row("/", 585e9), row("/home", 42e9)]), text("No")).0, "Disk space|42.0 GB|Free of 1 TB");
    assert_eq!(tile(system(), text("Yes, the kernel was updated")), ("Uptime|1 h|Restart needed".into(), place));
    assert_eq!(tile(reading(State::Failed, []), text("No")), ("Uptime|1 h|No restart needed".into(), place));
    // It doesn't say one thing first and another right after.
    for (disks, restart) in [(pending(), text("No")), (system(), pending())] {
        let (said, waiting) = tile(disks, restart);
        assert!(!said.contains(char::is_alphanumeric) && waiting == place, "{said}");
    }
}

/// How long a machine has been on matters most when it should have been restarted.
#[test]
fn the_uptime_says_whether_a_restart_is_needed() {
    let text = |why: &str| single(State::Ok, Value::Text(why.into()));
    let tile = |restart: Reading| {
        let mut s = machine(Hub::Monitor);
        s.metrics.put(Metric::BatteryCharge, reading(State::Unavailable, []));
        s.metrics.put(Metric::SystemRestartNeeded, restart);
        let rt = app(s, (1040.0, 900.0));
        let all = rt.elements();
        let mut words = all.iter().filter(|e| e.path.contains("/vital-third/")).filter_map(|e| e.text.clone());
        let tile = all.iter().find(|e| e.path.ends_with("/vital-third")).unwrap();
        (words.next_back().unwrap(), tile.rect)
    };
    let (said, place) = tile(text("No"));
    assert_eq!(said, "No restart needed");
    assert_eq!(tile(text("Yes, the kernel was updated")), ("Restart needed".into(), place));
    assert_eq!(tile(reading(State::Failed, [])), ("Since startup".into(), place));
    // While it is being read nothing is claimed, and nothing moves.
    let (said, waiting) = tile(reading(State::Pending, []));
    assert!(!said.contains("estart") && waiting == place, "{said}, {waiting:?}, {place:?}");
}

/// Home tells whether anything needs attention and leads there. The row keeps its height.
#[test]
fn home_tells_what_needs_attention() {
    let open = |problems: Reading| {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::DiagnosticsProblems, problems);
        app(s, (1040.0, 900.0))
    };
    let of = |all: &[&str]| {
        let rows = all.iter().map(|name| problem(name, "This service failed")).collect();
        open(Reading { rows, ..reading(State::Ok, []) })
    };
    let told = |rt: &Runtime<AppState>| {
        assert_eq!(rect_of(rt, "open-sentinel")[3], 56.0);
        let all = texts(rt);
        let at = all.iter().position(|t| t.contains("attention") || t.contains("roblems")).unwrap();
        (all[at].clone(), all[at + 1].clone())
    };
    let units = ["a", "b", "c", "d"].map(|name| format!("services.user {name}.service"));
    let units: Vec<_> = units.iter().map(String::as_str).collect();
    let is = |what: &str, which: &str| (what.to_string(), which.to_string());
    let watched = "Disks, drives, services, and Hyprland's configuration";
    assert_eq!(told(&open(Reading::default())), is("Checking for problems", watched));
    // Nobody looks while atmosd is gone.
    let mut rt = open(Reading::default());
    rt.state.metrics.lose(Some("the Atmos service was not found"));
    rt.state.gone = Some((0.0, true));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), is("Couldn't check for problems", "Not connected"));
    assert_eq!(told(&of(&[])), is("Nothing needs attention", watched));
    // That a setting can't be read is told where it is.
    assert_eq!(told(&of(&["audio.volume"])), is("Nothing needs attention", watched));
    assert_eq!(told(&of(&units[..1])), is("1 thing needs attention", "a: This service failed"));
    assert_eq!(told(&of(&units[..3])), is("3 things need attention", "Services: a, b, c"));
    // Of several kinds, each has the name of its page once. Hyprland has a row for each line it complains about.
    let kinds = ["disk /", "disk sda", "services.user a.service", "Hyprland 1", "Hyprland 2"];
    let all = "Disks: System, sda · Services: a · Hyprland's configuration";
    assert_eq!(told(&of(&kinds)), is("5 things need attention", all));
    assert_eq!(told(&of(&kinds[3..4])).1, "Hyprland's configuration: This service failed");
    assert_eq!(told(&of(&["Hyprland input.lua:12"])).1, "Hyprland: input.lua, line 12: This service failed");
    let long = problem("Hyprland 1", &"invalid value for a very long option ".repeat(30));
    let rt = open(Reading { rows: vec![long], ..reading(State::Ok, []) });
    let tall = rect_of(&rt, "open-sentinel")[3];
    assert!(tall > 56.0 && tall < 100.0, "it is {tall} high");
    let mut rt = of(&units);
    assert_eq!(told(&rt), is("4 things need attention", "Services: a, b, and 2 more"));
    press(&mut rt, "open-sentinel");
    assert_eq!(rt.state.active_hub, Hub::Sentinel);
    let mut rt = of(&units[..1]);
    let mut known = rt.state.metrics.get(Metric::DiagnosticsProblems).clone();
    known.rows[0]["ignored"] = json!(true);
    rt.state.metrics.put(Metric::DiagnosticsProblems, known);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), is("Nothing needs attention", "1 ignored"));
}

/// Each number at the top of Home leads to more about it, and the focus comes back to it. On Monitor, which
/// has all of that, they are only read.
#[test]
fn the_numbers_on_home_lead_to_more() {
    let without_battery = || {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::BatteryCharge, reading(State::Unavailable, []));
        s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text("No".into())));
        s
    };
    let due = || {
        let mut s = without_battery();
        s.metrics
            .put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text("Yes, the kernel was updated".into())));
        s
    };
    let on_home = || machine(Hub::Home);
    for (state, tile, hub, sight) in [
        (on_home(), "vital-cpu", Hub::Monitor, "/chart cpu.usage"),
        (on_home(), "vital-memory", Hub::Monitor, "/chart memory.usage"),
        (on_home(), "vital-third", Hub::Power, "/battery.charge"),
        (without_battery(), "vital-third", Hub::Disks, "/list disks.mounted ∕"),
        (due(), "vital-third", Hub::System, "/system.uptime"),
    ] {
        let mut rt = app(state, (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        // With the keyboard, as it is that which needs the focus back.
        for _ in 0..60 {
            if rt.elements().iter().any(|e| e.focused && e.path.ends_with(tile)) {
                break;
            }
            key(&mut rt, Key::Tab);
        }
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, hub, "{tile}");
        let [_, y, _, h] = rect_of(&rt, sight);
        assert!(y > 48.0 && y + h <= 700.0, "{sight} is at {y}, {h} high");
        rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, Hub::Home);
        let on = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(on.as_deref(), Some(tile));
    }
    let mut rt = app(on_home(), (1040.0, 700.0));
    press(&mut rt, "vital-cpu");
    assert_eq!(rt.state.active_hub, Hub::Monitor);
    // As one button that says all of it.
    let said = spoken(&app(machine(Hub::Home), (1040.0, 900.0)));
    let tile = said.iter().map(|(node, _)| node.to_string()).find(|node| node.contains("81%")).unwrap();
    assert!(!said.iter().any(|(node, _)| node["name"] == "81%" || node["label"] == "81%"), "{tile}");
    assert!(app(machine(Hub::Monitor), (1040.0, 900.0)).find("vital-cpu/head/chevron").is_none());
}

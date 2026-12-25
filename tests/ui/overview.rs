//! Home, Monitor and Sentinel.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{RED, app, asked, key, machine, press, reading, rect_of, settle, single, spoken, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};

#[test]
fn home_flips_its_tiles() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    let was = rt.state.metrics.flag(Metric::AudioMuted).unwrap();
    press(&mut rt, "quick audio.muted");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "audio.muted", "value": !was}));
}

/// Something wrong leads to where it can be dealt with: its list, searched for it when that is long.
#[test]
fn a_problem_leads_to_its_page() {
    let open = |key: &str| {
        let s = machine(Hub::Sentinel);
        let service = |i: usize| json!({"name": if i == 30 { "sys-bad.service".into() } else { format!("fine-{i}.service") }, "about": "", "state": "running", "running": true, "failed": i == 30, "at_start": true, "can_enable": true});
        let rows: Vec<_> = (0..40).map(service).collect();
        let mut rt = app(s, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, &format!("list diagnostics.problems {key} show"));
        settle(&mut rt);
        // atmosd answers what the page asks for as it opens.
        rt.state.metrics.put(Metric::ServicesSystem, Reading { rows, ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let rt = open("services.system sys-bad.service");
    assert_eq!(rt.state.active_hub, Hub::Services);
    assert_eq!(rt.state.typed("list services.system"), "sys-bad");
    assert!(texts(&rt).contains(&"1 of 40".into()) && !texts(&rt).contains(&"fine-1".into()));
    let rt = open("disk sda");
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Disks, Some("list disks.drives sda")));

    // The rows are like those of other lists, and no reason is cut off.
    let mut s = machine(Hub::Sentinel);
    let rows = vec![json!({"name": "Hyprland 1", "reason": "a long line ".repeat(40).trim()})];
    s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    let rt = app(s, (700.0, 900.0));
    let (name, why) = (rect_of(&rt, "Hyprland 1/labels/title"), rect_of(&rt, "/reason"));
    assert!((why[1] - name[1] - name[3] - 2.0).abs() < 1.0 && why[3] > 60.0, "{name:?} {why:?}");
    assert!(rt.find("list diagnostics.problems Hyprland 1 show").is_none());
}

/// A port that others can reach is only a warning when no firewall is in the way, and says why.
#[test]
fn an_open_port_warns_without_a_firewall() {
    let ports = |on: Option<bool>| {
        let mut s = machine(Hub::Sentinel);
        let row = |id: &str, address: &str, open| json!({"id": id, "protocol": "TCP", "port": 22, "address": address, "program": id, "app": "", "service": "", "open": open});
        let rows = [row("sshd", "Everywhere", true), row("local", "This machine only", false)];
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::NetworkListening, serde_json::from_value(table).unwrap());
        let firewall = on.map_or(reading(State::Unavailable, std::iter::empty::<(String, f64)>()), |on| {
            single(State::Ok, Value::Flag(on))
        });
        s.metrics.put(Metric::SecurityFirewall, firewall);
        let section = atmos::pages::of(Hub::Sentinel).iter().find(|s| s.title == "Open ports").unwrap();
        let entries = section.items[0].reorders().unwrap().entries(&s);
        entries.iter().map(|e| (e.detail.clone(), e.value.clone(), e.alert)).collect::<Vec<_>>()
    };
    let row = |detail: &str, alert| (detail.to_string(), "Port 22".to_string(), alert);
    let local = row("This machine only · TCP", false);
    assert_eq!(ports(Some(true)), [row("Open to the network · TCP", false), local.clone()]);
    assert_eq!(ports(None), [row("Open to the network · TCP", false), local.clone()]);
    assert_eq!(ports(Some(false)), [row("Open to the network, and the firewall is off · TCP", true), local]);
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

/// What others can reach comes first, and one port is there once for every reach.
#[test]
fn open_ports_are_listed_by_reach() {
    let row = |protocol: &str, port: u32, address: &str, program: &str| {
        let id = format!("{protocol} {port} {address}");
        let open = address != "This machine only";
        json!({"id": id, "protocol": protocol, "port": port, "address": address, "program": program, "app": "", "service": "", "open": open})
    };
    let rows = [
        row("TCP", 53, "This machine only", ""),
        row("UDP", 53, "This machine only", ""),
        row("UDP", 53, "172.17.0.1", ""),
        row("TCP", 3000, "This machine only", "node"),
        row("TCP", 9999, "Everywhere", ""),
        row("TCP", 22, "Everywhere", ""),
        row("UDP", 5353, "224.0.0.251", "chrome"),
        row("UDP", 9998, "ff02::fb", "game"),
    ];
    let mut s = machine(Hub::Sentinel);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::NetworkListening, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 4000.0)));
    let from = all.iter().position(|t| t == "Open ports").unwrap();
    let said: Vec<_> = all[from + 1..from + 22].iter().map(String::as_str).collect();
    let want = [
        ["A system program", "Open to the network · TCP", "Port 9999"],
        ["A system program, usually SSH", "Open to the network · TCP", "Port 22"],
        ["A system program, usually DNS", "Open at 172.17.0.1 · UDP", "Port 53"],
        // An address that is no machine's own: everyone who listens hears what is sent there.
        ["chrome", "Device discovery · Open to the network · UDP", "Port 5353"],
        ["game", "Open to the network · UDP", "Port 9998"],
        ["A system program, usually DNS", "This machine only · TCP and UDP", "Port 53"],
        ["node", "This machine only · TCP", "Port 3000"],
    ];
    assert_eq!(said, want.concat());
}

/// Of the programs of others only the service is known. Its name says little to most, so what its port is
/// for stands below it.
#[test]
fn a_port_of_a_service_names_it() {
    let row = |port: u32, address: &str, service: &str| {
        let id = format!("TCP {port} {address} {service}");
        let open = address != "This machine only";
        json!({"id": id, "protocol": "TCP", "port": port, "address": address, "program": "", "app": "", "service": service, "open": open})
    };
    let mut s = machine(Hub::Sentinel);
    let rows = [
        row(53, "This machine only", "systemd-resolved"),
        row(22, "Everywhere", "sshd"),
        row(46425, "This machine only", "docker"),
        row(50099, "This machine only", "docker"),
        row(80, "This machine only", "docker"),
        row(39000, "This machine only", "containerd"),
    ];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::NetworkListening, serde_json::from_value(table).unwrap());
    let all = atmos::pages::list_of(Hub::Sentinel, "list network.listening").unwrap().entries(&s);
    let told: Vec<_> = all.iter().map(|e| [e.title.as_str(), e.detail.as_str(), e.value.as_str()]).collect();
    let want = [
        ["sshd", "Open to the network · TCP", "Port 22"],
        ["containerd", "This machine only · TCP", "Port 39000"],
        ["docker", "This machine only · TCP · 80 to 50099", "3 ports"],
        ["systemd-resolved", "DNS · This machine only · TCP", "Port 53"],
    ];
    assert_eq!(told, want);
}

/// What stands still is said in words. A zero could be a sensor that doesn't work.
#[test]
fn a_fan_that_rests_says_so() {
    let mut s = machine(Hub::Monitor);
    let fans = [("Rear".to_string(), 0.0), ("Front".to_string(), 900.0)];
    s.metrics.put(Metric::SensorsFans, reading(State::Ok, fans));
    let all = texts(&app(s, (1040.0, 5000.0)));
    let after = |name: &str| all[all.iter().rposition(|t| t == name).unwrap() + 1..][0].clone();
    assert_eq!((after("Rear"), after("Front")), ("Stopped".into(), "900 RPM".into()));
}

/// Temperatures, fans and graphics memory are apart, as one card may have all three. A machine
/// without one of them says so.
#[test]
fn each_kind_of_sensor_has_a_section() {
    let mut s = machine(Hub::Monitor);
    let one = |v: f64| reading(State::Ok, [("Card".to_string(), v)]);
    s.metrics.put(Metric::SensorsTemperature, one(47.0));
    s.metrics.put(Metric::SensorsLimits, reading(State::Unavailable, []));
    s.metrics.put(Metric::SensorsFans, reading(State::Ok, []));
    s.metrics.put(Metric::GpuMemoryUsed, one(1_073_741_824.0));
    let all = texts(&app(s, (1040.0, 5000.0)));
    let from = all.iter().position(|t| t == "Temperature sensors").unwrap();
    let want = ["Temperature sensors", "Sensor", "Temperature", "Card", "47 °C", "Fan speeds", "No fans"];
    assert_eq!(all[from..][..7], want);
    assert_eq!(all[from + 7..][..3], ["Graphics memory in use", "Card", "1.0 GB"]);
}

/// Each temperature stands beside how hot its sensor may get, below the names of both. One that is as hot is red,
/// and one without a limit has only what it measures.
#[test]
fn temperatures_are_told_with_their_limits() {
    let mut s = machine(Hub::Monitor);
    let now = [("Card".to_string(), 53.2), ("Drive".to_string(), 94.0), ("Wi-Fi".to_string(), 40.0)];
    s.metrics.put(Metric::SensorsTemperature, reading(State::Ok, now));
    let limits = [("Card".to_string(), 110.0), ("Drive".to_string(), 93.85)];
    s.metrics.put(Metric::SensorsLimits, reading(State::Ok, limits));
    let rt = app(s, (560.0, 5000.0));
    let all = texts(&rt);
    let from = all.iter().position(|t| t == "Temperature sensors").unwrap();
    let want =
        ["Sensor", "Temperature", "Limit", "Card", "53 °C", "110 °C", "Drive", "94 °C", "94 °C", "Wi-Fi", "40 °C"];
    assert_eq!(all[from + 1..][..want.len()], want);
    // The columns end where their names do.
    let end = |path: &str| {
        let [x, _, w, _] = rect_of(&rt, path);
        x + w
    };
    let list = "list sensors.temperature";
    assert!((end(&format!("/{list} heads/columns/Temperature")) - end(&format!("/{list} Card value"))).abs() < 1.0);
    assert!((end("/amount-box/Limit") - end(&format!("/{list} Card/control/amount-box/words"))).abs() < 1.0);
    let color = |name: &str| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with(&format!("/{list} {name} value"))).unwrap().text_color
    };
    assert_eq!(color("Card"), color("Wi-Fi"));
    assert_ne!(color("Card"), color("Drive"));
}

/// Many sensors can be searched, and be in the order of how hot they are, as other long lists.
#[test]
fn the_hottest_sensor_can_be_first() {
    let list = "list sensors.temperature";
    let sensors = |count: usize| {
        let mut s = machine(Hub::Monitor);
        let now = (0..count).map(|i| (format!("Sensor {i:02}"), 40.0 + ((i * 7) % 12) as f64 + 0.1 * i as f64));
        s.metrics.put(Metric::SensorsTemperature, reading(State::Ok, now.collect::<Vec<_>>()));
        s.metrics.put(Metric::SensorsLimits, reading(State::Ok, [("Sensor 00".to_string(), 110.0)]));
        app(s, (1040.0, 5000.0))
    };
    let names = |rt: &Runtime<AppState>| {
        let named = |t: &String| t.strip_prefix("Sensor ").filter(|n| n.len() == 2).map(str::to_string);
        texts(rt).iter().filter_map(named).collect::<Vec<_>>()
    };
    let few = sensors(6);
    assert!(few.find(&format!("{list} order-Temperature")).is_none(), "all of them are in sight");
    let mut rt = sensors(12);
    let by_name = names(&rt);
    assert!(by_name.is_sorted() && by_name.len() == 12, "{by_name:?}");
    press(&mut rt, &format!("{list} order-Temperature"));
    settle(&mut rt);
    let hottest = names(&rt);
    // The numbers are those of i * 7 modulo 12.
    assert_eq!((hottest[0].as_str(), hottest[11].as_str()), ("05", "00"), "{hottest:?}");
    press(&mut rt, &format!("{list} order-Sensor"));
    settle(&mut rt);
    assert_eq!(names(&rt), by_name);
    press(&mut rt, list);
    write(&mut rt, "sensor 07");
    settle(&mut rt);
    assert_eq!(names(&rt), ["07"]);
}

/// Graphics memory is told of how much there is, with a bar as for a disk. A card that doesn't tell its total, or
/// one that can't be right, has only the number.
#[test]
fn graphics_memory_is_told_of_all_there_is() {
    const GB: f64 = 1_073_741_824.0;
    let used = [("Large".to_string(), 4.0 * GB), ("Odd".to_string(), 2.0 * GB), ("Silent".to_string(), GB)];
    let card = |name: &str, memory: Option<f64>| json!({"address": name, "name": name, "driver": "", "memory": memory});
    let rows = vec![card("Large", Some(16.0 * GB)), card("Odd", Some(GB)), card("Silent", None)];
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Monitor);
        s.metrics.put(Metric::GpuMemoryUsed, reading(State::Ok, used.clone()));
        s.metrics.put(Metric::HardwareGraphics, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let rt = app(s, (width, 5000.0));
        let all = texts(&rt);
        let from = all.iter().position(|t| t == "Graphics memory in use").unwrap();
        assert_eq!(all[from + 1..][..6], ["Large", "4.0 GB of 16 GB", "Odd", "2.0 GB", "Silent", "1.0 GB"], "{width}");
        let bars =
            rt.elements().iter().filter(|e| e.path.contains("list gpu.memory_used") && e.role == "meter").count();
        assert_eq!(bars, 1, "{width}");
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

/// A program of many processes is one row, that says so and ends them all.
#[test]
fn a_program_is_one_row() {
    let mut s = machine(Hub::Monitor);
    let row = |pid: &str, name: &str, parts: u32| json!({"pid": pid, "name": name, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": parts, "app": "", "icon": ""});
    let rows = vec![row("7", "browser", 13), row("8", "bar", 1)];
    s.metrics.put(Metric::SystemProcesses, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 6000.0));
    let said = texts(&rt);
    for line in ["13 processes", "Process 8"] {
        assert!(said.iter().any(|t| t == line), "{line}: {said:?}");
    }
    press(&mut rt, "list system.processes 7 button 1");
    let said = texts(&rt);
    let question = "All 13 of its processes are stopped at once. Unsaved work is lost.";
    assert!(said.iter().any(|t| t == question), "{said:?}");
}

/// Programs of one name are told apart by the folder that each works in, of which a narrow window keeps the end.
#[test]
fn like_programs_say_where_they_work() {
    let shown = |width: f32| {
        let mut s = machine(Hub::Sentinel);
        let row = |pid: &str, folder: &str| json!({"pid": pid, "name": "agent", "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": 1, "app": "Agent", "icon": "", "folder": folder});
        let rows = vec![row("1234567", "~/Work/customers/site"), row("8", "~/Work/customers/shop"), row("9", "~")];
        s.metrics.put(Metric::SystemProcesses, Reading { rows, ..reading(State::Ok, []) });
        app(s, (width, 1600.0))
    };
    let mut rt = shown(1040.0);
    let said = texts(&rt);
    for line in
        ["~/Work/customers/site · process 1234567", "~/Work/customers/shop · process 8", "Home folder · process 9"]
    {
        assert!(said.iter().any(|t| t == line), "{line}: {said:?}");
    }
    press(&mut rt, "list system.processes 1234567 button 0");
    let said = texts(&rt);
    let question = "Process 1234567 in ~/Work/customers/site is asked to close. Unsaved work may be lost.";
    assert!(said.iter().any(|t| t == question), "{said:?}");

    let said = texts(&shown(560.0));
    for end in ["/site", "/shop"] {
        assert!(said.iter().any(|t| t.starts_with('…') && t.ends_with(end)), "{end}: {said:?}");
    }
    // With a little more room it says which of those in a folder it is, too.
    let said = texts(&shown(640.0));
    let which = "/site · process 1234567";
    assert!(said.iter().any(|t| t.starts_with('…') && t.ends_with(which)), "{said:?}");
}

/// Before the desktop is ended by mistake, it says what goes with it. Atmos can't end what it needs itself.
#[test]
fn ending_the_desktop_says_so() {
    let mut s = machine(Hub::Sentinel);
    let row = |pid: &str, name: &str, own: bool| json!({"pid": pid, "name": name, "user": "me", "own": own, "cpu": 1.0, "memory": 1.0, "parts": 1, "app": "", "icon": ""});
    let rows = vec![
        row("1", "systemd", false),
        row("2", "systemd", true),
        row("3", "Hyprland", true),
        row("4", "atmosd", true),
    ];
    s.metrics.put(Metric::SystemProcesses, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    for pid in ["1", "4"] {
        assert!(rt.find(&format!("list system.processes {pid} button 0")).is_none(), "{pid}");
    }
    for (pid, button) in [("2", 0), ("2", 1), ("3", 0), ("3", 1)] {
        press(&mut rt, &format!("list system.processes {pid} button {button}"));
        let said = texts(&rt);
        let question = "The desktop closes, and every program on it. Unsaved work is lost.";
        assert!(said.iter().any(|t| t == question), "{pid}: {said:?}");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "{pid}");
    }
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
    let row = |path: &str, free: f64| json!({"path": path, "device": path, "kind": "btrfs", "size": 1e12, "used": 1e12 - free, "free": free});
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

/// A running program has the icon of its app, and one that is no app a plain one in the same place.
#[test]
fn busy_programs_have_their_icons() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-busy-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("icon.png");
    std::fs::write(&file, RED).unwrap();
    let mut s = machine(Hub::Sentinel);
    let mut busy = s.metrics.get(Metric::SystemProcesses).clone();
    busy.rows[0]["icon"] = json!(file.display().to_string());
    s.metrics.put(Metric::SystemProcesses, busy);
    let rt = app(s, (1040.0, 1200.0));
    let all = rt.elements();
    let ends = |end: &str| -> Vec<_> {
        all.iter().filter(|e| e.path.contains("system.processes ") && e.path.ends_with(end)).collect()
    };
    let (icons, glyphs) = (ends("/icon"), ends("/icon/glyph"));
    assert_eq!((icons.len(), glyphs.len()), (3, 2), "{:?}", icons.iter().map(|e| &e.path).collect::<Vec<_>>());
    assert!(icons.iter().all(|e| e.rect[0] == icons[0].rect[0] && e.rect[2] == icons[0].rect[2]));
    std::fs::remove_dir_all(folder).unwrap();
}

/// All lists of programs on a page have an icon, one below the other, so that their names line up.
#[test]
fn the_programs_of_sentinel_line_up() {
    let rt = app(machine(Hub::Sentinel), (1040.0, 1600.0));
    let icons = |list: &str| -> Vec<f32> {
        let all = rt.elements().into_iter().filter(|e| e.path.contains(&format!("list {list} ")));
        all.filter(|e| e.path.ends_with("/icon")).map(|e| e.rect[0]).collect()
    };
    let (busy, ports) = (icons("system.processes"), icons("network.listening"));
    assert_eq!((busy.len(), ports.len()), (3, 7));
    assert!(busy.iter().chain(&ports).all(|x| *x == busy[0]), "{busy:?} {ports:?}");
}

/// A problem that is known can be ignored: it stays in the list, quietly and last, but no longer
/// counts in the sidebar. It does again once something else is wrong with the same thing.
#[test]
fn a_known_problem_can_be_ignored() {
    let problems = |s: &mut AppState, all: &[(&str, &str)]| {
        let rows = all.iter().map(|(name, reason)| json!({"name": name, "reason": reason})).collect();
        s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    };
    let count = |rt: &Runtime<AppState>| atmos::pages::troubles(&rt.state);
    let top = |rt: &Runtime<AppState>, words: &str| {
        let all = rt.elements();
        all.into_iter().find(|e| e.text.as_deref() == Some(words)).unwrap_or_else(|| panic!("no {words}")).rect[1]
    };
    let mut s = machine(Hub::Sentinel);
    problems(&mut s, &[("disk /data", "96 % full"), ("services.user backup.service", "This service failed")]);
    let mut rt = app(s, (1040.0, 900.0));
    assert_eq!(count(&rt), 2);
    assert!(top(&rt, "96% full") < top(&rt, "This service failed"));

    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(count(&rt), 1);
    // Not under the pointer, where a second press would ignore the next one.
    assert!(top(&rt, "96% full") < top(&rt, "This service failed"));
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert!(top(&rt, "96% full") > top(&rt, "This service failed"));
    assert!(texts(&rt).iter().any(|t| t == "Stop ignoring"));

    // Only fuller, and then something else.
    problems(&mut rt.state, &[("disk /data", "97 % full")]);
    assert_eq!(count(&rt), 0);
    problems(&mut rt.state, &[("disk /data", "Can only be read")]);
    assert_eq!(count(&rt), 1);

    problems(&mut rt.state, &[("disk /data", "97 % full")]);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(count(&rt), 1);

    // It has become worse since it was ignored.
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(count(&rt), 0);
    problems(&mut rt.state, &[("disk /data", "99 % full")]);
    assert_eq!(count(&rt), 1);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    problems(&mut rt.state, &[("disk /data", "100 % full")]);
    assert_eq!(count(&rt), 0);
    // Counting it again counts all of that.
    problems(&mut rt.state, &[("disk /data", "97 % full")]);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    problems(&mut rt.state, &[("disk /data", "99 % full")]);
    assert_eq!(count(&rt), 1);

    // A complaint about the configuration stays ignored when another comes before it, and the same
    // one about another line isn't.
    problems(&mut rt.state, &[("Hyprland 1", "input.lua:12: no such option")]);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems Hyprland 1 button 0");
    assert_eq!(count(&rt), 0);
    let two = [("Hyprland 1", "input.lua:4: no such option"), ("Hyprland 2", "input.lua:12: no such option")];
    problems(&mut rt.state, &two);
    assert_eq!(count(&rt), 1);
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
        let rows = all.iter().map(|name| json!({"name": name, "reason": "This service failed"})).collect();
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
    assert_eq!(told(&of(&["Hyprland input.lua:12"])).1, "input.lua, line 12: This service failed");
    let long = json!({"name": "Hyprland 1", "reason": "invalid value for a very long option ".repeat(30)});
    let rt = open(Reading { rows: vec![long], ..reading(State::Ok, []) });
    let tall = rect_of(&rt, "open-sentinel")[3];
    assert!(tall > 56.0 && tall < 100.0, "it is {tall} high");
    let mut rt = of(&units);
    assert_eq!(told(&rt), is("4 things need attention", "Services: a, b, and 2 more"));
    press(&mut rt, "open-sentinel");
    assert_eq!(rt.state.active_hub, Hub::Sentinel);
    let mut rt = of(&units[..1]);
    rt.state.ignore("services.user a.service: This service failed");
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), is("Nothing needs attention", "1 ignored"));
}

/// A program that is an app has the name that people know, and says its own where that differs.
#[test]
fn programs_have_the_names_of_their_apps() {
    let mut s = machine(Hub::Sentinel);
    let row = |pid: &str, name: &str, app: &str| json!({"pid": pid, "name": name, "app": app, "user": if pid == "5" { "root" } else { "me" }, "own": pid != "5", "cpu": 1.0, "memory": 1.0, "parts": 1, "icon": ""});
    let table =
        |rows: Vec<serde_json::Value>| serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(
        Metric::SystemProcesses,
        table(vec![
            row("1", "chrome", "Google Chrome"),
            row("2", "ghostty", "Ghostty"),
            row("3", "atmosd", ""),
            row("4", "Shop.exe", "Shop"),
            row("5", "sshd", ""),
            row("6", "grok-bot", "Grok Bot"),
            row("7", "agy", "Antigravity"),
        ]),
    );
    let port = json!({"id": "a", "protocol": "UDP", "port": 5353, "address": "Everywhere", "program": "chrome", "app": "Google Chrome", "service": "", "open": true});
    s.metrics.put(Metric::NetworkListening, table(vec![port]));
    let rt = app(s, (1040.0, 1600.0));
    let all = texts(&rt);
    assert_eq!(all.iter().filter(|t| *t == "Google Chrome").count(), 2);
    let told = ["Process 1", "Process 2", "Process 3", "Process 4", "Process 5 · root", "Process 6", "Process 7 · agy"];
    for want in told.into_iter().chain(["Ghostty", "atmosd", "Shop", "Grok Bot"]) {
        assert!(all.iter().any(|t| t == want), "no {want}: {all:?}");
    }
}

/// Programs of one name differ in the number of their process, which is there in the narrowest window too.
#[test]
fn the_number_of_a_process_is_never_cut_off() {
    let mut s = machine(Hub::Sentinel);
    let row = |pid: &str, user: &str| json!({"pid": pid, "name": "agy", "app": "Antigravity", "user": user, "own": user == "me", "cpu": 1234.5, "memory": 999.0 * 1048576.0, "parts": 1, "icon": ""});
    let rows = [row("4194303", "me"), row("4194302", "systemd-resolve")];
    s.metrics
        .put(Metric::SystemProcesses, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let rt = app(s, (560.0, 2000.0));
    for line in ["Process 4194303 · agy", "Process 4194302 · agy · systemd-resolve"] {
        // Whoever hears the row is told all of it.
        let heard = |e: &rune::ElementInfo| [&e.text, &e.label].iter().any(|t| t.as_deref() == Some(line));
        let told = rt.elements().into_iter().find(heard).expect(line);
        let number = rune::text::advance("Process 4194303", atmos::theme::type_::HINT);
        assert!(told.rect[2] >= number, "{line}: {} of {number}", told.rect[2]);
    }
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

/// A program with many ports is one row, which stays where it is as they come and go.
#[test]
fn a_program_is_listed_once_with_all_its_ports() {
    let ports = |all: &[(&str, u32, &str, &str)]| {
        let row = |(program, port, protocol, address): &(&str, u32, &str, &str)| json!({"id": format!("{protocol} {port} {address}"), "app": "", "service": "", "program": program, "port": port, "protocol": protocol, "address": address, "open": *address != "This machine only"});
        let mut s = machine(Hub::Sentinel);
        let rows = all.iter().map(row).collect();
        s.metrics.put(Metric::NetworkListening, Reading { rows, ..reading(State::Ok, []) });
        atmos::pages::list_of(Hub::Sentinel, "list network.listening").unwrap().entries(&s)
    };
    let (all, here) = ("Everywhere", "This machine only");
    let one = ports(&[
        ("", 22, "TCP", all),
        ("game", 40001, "UDP", all),
        ("", 41641, "UDP", all),
        ("game", 33058, "UDP", all),
        ("game", 50000, "TCP", all),
        ("Agent", 60000, "TCP", all),
        ("game", 3000, "TCP", here),
        ("game", 2000, "TCP", here),
    ]);
    let told: Vec<_> = one.iter().map(|e| [e.title.as_str(), e.detail.as_str(), e.value.as_str()]).collect();
    let expected = [
        ["A system program, usually SSH", "Open to the network · TCP", "Port 22"],
        ["A system program, usually Tailscale", "Open to the network · UDP", "Port 41641"],
        ["Agent", "Open to the network · TCP", "Port 60000"],
        ["game", "Open to the network · TCP and UDP · 33058 to 50000", "3 ports"],
        ["game", "This machine only · TCP", "Ports 2000 and 3000"],
    ];
    assert_eq!(told, expected);
    // Other ports, and in another order.
    let other = ports(&[("game", 9, "UDP", all), ("", 41641, "UDP", all), ("Agent", 60000, "TCP", all)]);
    let keys: Vec<_> = other.iter().map(|e| &e.key).collect();
    assert_eq!(keys, [&one[1].key, &one[2].key, &one[3].key]);
}

/// What the parts of the desktop are for is told in the narrowest window too, by all of its words.
#[test]
fn what_a_part_of_the_desktop_is_for_always_fits() {
    let parts = "Hyprland start-hyprland quickshell Xwayland wineserver gamescope pipewire pipewire-pulse wireplumber \
                 dbus-broker systemd-journald dockerd gnome-keyring-daemon systemd";
    let mut s = machine(Hub::Sentinel);
    let row = |name: &str| json!({"pid": name, "name": name, "app": "", "user": "me", "own": true, "cpu": 1234.5, "memory": 999.0 * 1048576.0, "parts": 1, "icon": ""});
    let rows: Vec<_> = parts.split_whitespace().map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table).unwrap());
    let rt = app(s, (560.0, 3000.0));
    for part in parts.split_whitespace() {
        let line =
            rt.elements().into_iter().find(|e| e.path.ends_with(&format!("system.processes {part} hint"))).unwrap();
        let said = line.text.unwrap();
        assert!(!said.to_lowercase().starts_with("process"), "{part} doesn't say what it is for: {said}");
        let wide = rune::text::advance(&said, atmos::theme::type_::HINT);
        assert!(wide <= line.rect[2], "{part}: {said} is {wide} in {}", line.rect[2]);
    }
}

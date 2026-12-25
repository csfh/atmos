//! The programs that listen for others.

use crate::{app, machine, reading, single, texts};
use atmos::Hub;
use atmos::metrics::{Metric, Reading, State, Value};
use serde_json::json;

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

//! Networks, drives and other devices.

use crate::{app, asked, machine, press, reading, settle, single, texts};
use atmos::metrics::{Done, Metric, State, Value};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Of what a machine with containers has, only what says something is listed, with its own first.
#[test]
fn connections_are_the_ones_that_matter() {
    let row = |name: &str, kind: &str, state: &str, address: &str| json!({"name": name, "kind": kind, "state": state, "connection": name, "address": address, "hardware": "00"});
    let mut named = row("br-9ad9e8b7f2eb", "Bridge", "connected", "172.25.0.1/16");
    named["network"] = json!("shop_default");
    let rows = [
        row("br-18b85740fde2", "Bridge", "connected", "172.18.0.1/16"),
        named,
        row("enp1s0", "Ethernet", "connected", "192.0.2.7/24"),
        row("eth0", "Ethernet", "unavailable", ""),
        row("veth93ef7c4", "Ethernet", "unmanaged", ""),
        row("wlan0", "Wi-Fi", "unavailable", ""),
    ];
    let mut s = machine(Hub::Network);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::NetworkInterfaces, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 4000.0)));
    let at = |said: &str| all.iter().position(|t| t == said).unwrap_or_else(|| panic!("{said}: {all:?}"));
    assert!(at("Ethernet · enp1s0") < at("Docker network · br-18b85740fde2"));
    assert_eq!(at("Docker network · shop_default") + 1, at("br-9ad9e8b7f2eb · 00"));
    let _ = (at("No cable"), at("Off"));
    assert!(!all.iter().any(|t| t.contains("veth") || t.contains("Unmanaged")), "{all:?}");
}

/// The waves of a network that aren't lit are still there, in the same place.
#[test]
fn networks_show_how_strong_they_are() {
    let rt = app(machine(Hub::Network), (1040.0, 2000.0));
    let all = rt.elements();
    let of = |end: &str| {
        let of = all.iter().filter(|e| e.path.contains("/list network.wifi_networks ") && e.path.ends_with(end));
        of.map(|e| e.rect).collect::<Vec<_>>()
    };
    assert_eq!(of("/icon/glyph").len(), 3);
    assert_eq!(of("/icon/glyph"), of("/icon/unlit"));
}

/// A drive has the icon of its kind. What is kept on it hasn't: how much is free needs the room.
#[test]
fn drives_have_the_icon_of_their_kind() {
    let icons =
        [("NVMe SSD", "solid-state"), ("SSD", "solid-state"), ("Hard disk", "hard-drive-2-line"), ("USB", "usb-stick")];
    for (kind, want) in icons {
        assert_eq!(atmos::ui::icons::device(kind).unwrap().name, want);
    }
    let rt = app(machine(Hub::Disks), (560.0, 900.0));
    let of = |list: &str| {
        let all = rt.elements();
        all.iter().filter(|e| e.path.contains(&format!("list {list} ")) && e.path.ends_with("/icon/glyph")).count()
    };
    assert_eq!((of("disks.drives"), of("disks.mounted")), (3, 0));
}

/// Only what can be taken out is ejected. Its row goes with it, so a toast says that it is safe. Why
/// it failed is told in the row, and nowhere else.
#[test]
fn a_stick_is_ejected() {
    const EJECT: &str = "list disks.drives sdc button 0";
    let toast = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.contains("/toast-"));
    let start = || {
        let mut rt = app(machine(Hub::Disks), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.unsent.clear();
        press(&mut rt, EJECT);
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "disks.eject", "value": {"device": "sdc"}}));
        rt
    };
    let answer = |rt: &mut Runtime<AppState>, answer: Result<Done, String>| {
        let id = 1_000_000;
        (id..id + 3).for_each(|id| rt.state.metrics.answer(id, answer.clone().map_err(Into::into)));
        rt.invalidate();
        settle(rt);
    };
    let without = |rt: &mut Runtime<AppState>| {
        let mut drives = rt.state.metrics.get(Metric::DisksDrives).clone();
        drives.rows.retain(|row| row["device"] != "sdc");
        rt.state.metrics.put(Metric::DisksDrives, drives);
        rt.invalidate();
        settle(rt);
    };
    assert_eq!(texts(&start()).iter().filter(|t| *t == "Eject").count(), 1);

    let good = "You can take out Ultra now.";
    let mut rt = start();
    answer(&mut rt, Ok(good.into()));
    without(&mut rt);
    assert!(toast(&rt) && texts(&rt).contains(&good.into()), "{:?}", texts(&rt));
    assert!(rt.find("toast-show").is_none(), "this is its page");

    let mut rt = start();
    answer(&mut rt, Err("a program still uses it".into()));
    assert!(texts(&rt).iter().any(|t| t.contains("still uses it")) && !toast(&rt), "{:?}", texts(&rt));
    without(&mut rt);
    assert!(!toast(&rt), "it was taken out all the same");
}

/// The list of firmware has only what there is an update for. Without any, that is all that can be said.
#[test]
fn no_firmware_updates_says_nothing_about_the_devices() {
    let mut s = machine(Hub::Drivers);
    s.metrics.put(Metric::DriversFirmware, reading(State::Ok, []));
    let all = texts(&app(s, (1040.0, 900.0)));
    assert!(all.contains(&"No firmware updates available".into()), "{all:?}");
    let all = texts(&app(machine(Hub::Drivers), (1040.0, 900.0)));
    assert!(!all.contains(&"No firmware updates available".into()) && all.iter().any(|t| t.contains(" → ")), "{all:?}");
}

/// Containers come and go, each with a network of its own. What the machine is connected with stays put.
#[test]
fn the_address_stands_above_the_adapters() {
    let rt = app(machine(Hub::Network), (1040.0, 2400.0));
    let shown = rt.elements();
    let top = |text: &str| shown.iter().find(|e| e.text.as_deref() == Some(text)).expect(text).rect[1];
    for text in ["IP address", "Router address", "Download speed", "DNS provider", "Speed test"] {
        assert!(top(text) < top("Network adapters"), "{text}");
    }
}

/// What was deleted still takes room, which is no use to know without a way to have it back. That asks first, as
/// nothing brings those files back.
#[test]
fn the_trash_is_emptied_after_a_question() {
    for (takes, button) in [("27.4 GB", true), ("Empty", false)] {
        let mut s = machine(Hub::Disks);
        s.metrics.put(Metric::DisksTrash, single(State::Ok, Value::Text(takes.into())));
        let mut rt = app(s, (560.0, 1400.0));
        assert!(texts(&rt).contains(&takes.into()), "{takes}: {:?}", texts(&rt));
        assert_eq!(rt.find("disks.empty_trash button").is_some(), button, "{takes}");
        if button {
            press(&mut rt, "disks.empty_trash button");
            assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&mut rt)["key"], "disks.empty_trash");
        }
    }
}

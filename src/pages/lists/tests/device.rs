//! The parts of the machine and what is connected to it.

use super::super::*;
use super::machine;
use crate::metrics::Metric;
use crate::pages::Mark;
use crate::state::AppState;
use serde_json::json;

#[test]
fn versions_and_disks_are_told_plainly() {
    let said = ["1:7.3.10-4", "3.35.11-1", "r12.ab-c-2", "5"].map(version);
    assert_eq!(said, ["7.3.10", "3.35.11", "r12.ab-c", "5"]);
    let said = ["/", "/boot", "/mnt/data", "/run/media/user/My stick/"].map(volume);
    assert_eq!(said, ["System", "Startup files", "data", "My stick"]);

    let mut s = AppState::default();
    let row = |name, version, available| json!({"name": name, "version": version, "available": available});
    let rows = [
        row("new", "1:4.6.1-1", "1:4.6.2-1"),
        row("rebuilt", "1:7.3.10-4", "1:7.3.10-5"),
        row("renumbered", "5.0-1", "1:5.0-1"),
        json!({"name": "linux", "version": "1-1", "available": "2-1", "restart": true, "about": "The Linux kernel"}),
        json!({"name": "mise", "version": "1-1", "available": "2-1", "about": "dev tools"}),
        json!({"name": "fzf", "version": "1-1", "available": "2-1", "about": "fzf finds files"}),
        json!({"name": "bpf", "version": "1-1", "available": "2-1", "about": "eBPF tools"}),
    ];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwareUpdates, serde_json::from_value(table).unwrap());
    let values: Vec<_> = updates(&s).into_iter().map(|entry| entry.value).collect();
    assert_eq!(values[..4], ["4.6.1 → 4.6.2", "7.3.10-4 → 7.3.10-5", "5.0-1 → 1:5.0-1", "1 → 2"]);
    let details: Vec<_> = updates(&s).into_iter().map(|entry| entry.detail).collect();
    assert_eq!(details[..4], ["", "", "", "Needs a restart · The Linux kernel"]);
    assert_eq!(details[4..], ["Dev tools", "fzf finds files", "eBPF tools"]);
}

#[test]
fn a_device_nearby_says_what_it_is_once() {
    let mut s = machine();
    let rows = json!([
        {"address": "1", "name": "JBL 3", "kind": "Speaker"},
        {"address": "2", "name": "Somebody's Phone", "kind": "Phone"},
        {"address": "3", "name": "Thing", "kind": ""},
    ]);
    let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::BluetoothNearby, rows);
    let all = nearby(&s);
    assert_eq!(all.iter().map(|e| e.detail.as_str()).collect::<Vec<_>>(), ["Speaker", "", ""]);
    assert_eq!(all[1].mark, Some(Mark::Device("Phone".into())));
}

/// Connect asks no password of a saved network, which nothing else would explain.
#[test]
fn a_network_says_whether_it_is_known() {
    let mut s = machine();
    let row = |name: &str, connected: bool, saved: bool| json!({"name": name, "signal": 90, "secure": true, "connected": connected, "saved": saved});
    let rows = [row("Home", true, true), row("Work", false, true), row("Cafe", false, false)];
    let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::NetworkWifiNetworks, rows);
    let all = wifi(&s);
    let said: Vec<_> = all.iter().map(|e| (e.detail.as_str(), e.value.as_str(), e.buttons[0].fields.len())).collect();
    let expected =
        [("Connected · Strong · Secured", "", 0), ("Saved · Strong · Secured", "", 0), ("Strong · Secured", "", 1)];
    assert_eq!(said, expected);
}

/// A drive says what is on it, by the names in the list of disks. One with nothing in use says nothing.
#[test]
fn a_drive_says_what_it_contains() {
    let mut s = machine();
    let drive = |device: &str| json!({"device": device, "model": "One", "size": 2e12, "kind": "SSD", "health": "Good"});
    let disk = |path: &str, drive: Option<&str>| json!({"path": path, "device": "/dev/x", "kind": "ext4", "size": 9, "used": 1, "free": 8, "drive": drive});
    let disks = json!([
        disk("/", Some("sda")),
        disk("/boot", Some("sda")),
        disk("/mnt/data", Some("sdb")),
        disk("/mnt/server", None)
    ]);
    for (metric, rows) in
        [(Metric::DisksDrives, json!([drive("sda"), drive("sdb"), drive("sdc")])), (Metric::DisksMounted, disks)]
    {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    }
    let said: Vec<_> = drives(&s).into_iter().map(|e| e.detail.to_string()).collect();
    assert_eq!(said, ["SSD · 2 TB · Contains System, Startup files", "SSD · 2 TB · Contains “data”", "SSD · 2 TB"]);
}

#[test]
fn a_failing_drive_stands_out() {
    let mut s = machine();
    let mut drive = |health: &str| {
        let rows =
            json!([{"device": "nvme0n1", "model": "Fast One", "size": 2000, "kind": "NVMe SSD", "health": health}]);
        let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::DisksDrives, rows);
        let e = drives(&s).remove(0);
        (e.value, e.detail.split(" · ").next().unwrap().to_string(), e.alert)
    };
    let said = |value: &str, detail: &str, alert| (value.to_string(), detail.to_string(), alert);
    assert_eq!(drive("Good"), said("Good", "NVMe SSD", false));
    assert_eq!(drive("It doesn't say"), said("Health unknown", "NVMe SSD", false));
    assert_eq!(drive("Too hot"), said("Too hot", "NVMe SSD", true));
    assert_eq!(drive("Failing"), said("Failing", "NVMe SSD", true));
    let why = "Its spare space is used up";
    assert_eq!(drive("Failing: its spare space is used up"), said("Failing", why, true));
}

/// Eight modules that are alike are one row. As many as fit in a desktop are not, and none that differ.
#[test]
fn many_equal_memory_modules_are_one_row() {
    let said = |sizes: &[f64]| {
        let module = |(i, gigabytes): (usize, &f64)| json!({"slot": format!("Slot {i}"), "size": gigabytes * 1073741824.0, "kind": "DDR5", "speed": "8000 MT/s", "maker": "Micron"});
        let rows: Vec<_> = sizes.iter().enumerate().map(module).collect();
        let mut s = AppState::default();
        let reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::HardwareMemory, reading);
        device::memory(&s).iter().map(|e| format!("{} | {} | {}", e.title, e.detail, e.value)).collect::<Vec<_>>()
    };
    assert_eq!(said(&[16.0; 8]), ["8 modules of 16 GB | Micron · DDR5 · 8000 MT/s | 128 GB"]);
    assert_eq!(said(&[16.0; 4]).len(), 4);
    assert_eq!(said(&[16.0; 4])[0], "Slot 0 | Micron · DDR5 · 8000 MT/s | 16 GB");
    assert_eq!(said(&[16.0, 16.0, 16.0, 16.0, 16.0, 32.0]).len(), 6);
    assert!(said(&[]).is_empty());
}

/// A television has dozens of rates for a few sizes. Each size is there once, with the rate nearest to the one
/// now, and the rates are those of the size now.
#[test]
fn a_size_is_chosen_apart_from_its_rate() {
    let mut s = AppState::default();
    let modes = "3840x2160@60 3840x2160@59.94 3840x2160@30 1920x1080@144 1920x1080@60 1920x1080@30 800x600@75";
    let picks = |s: &mut AppState, mode: &str| {
        let row = json!({
            "name": "DP-1", "title": "Dell", "on": true, "mode": mode, "modes": modes, "scale": 1, "scales": "1",
            "rotation": "0", "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
        });
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap();
        s.metrics.put(Metric::DisplaysConnected, table);
        let picks = displays(s).remove(0).picks;
        assert_eq!([picks[0].label, picks[1].label], ["Resolution", "Refresh rate"]);
        assert!(picks[..2].iter().all(|pick| pick.options.iter().any(|option| option.value == pick.now)));
        let call = (picks[0].choose)("800x600@75").request()["value"].clone();
        assert_eq!(call, json!({"display": "DP-1", "mode": "800x600@75"}));
        [0, 1].map(|i| picks[i].options.iter().map(|o| format!("{}={}", o.label, o.value)).collect::<Vec<_>>())
    };
    let [sizes, rates] = picks(&mut s, "3840x2160@59.94");
    assert_eq!(sizes, ["3840 × 2160=3840x2160@59.94", "1920 × 1080=1920x1080@60", "800 × 600=800x600@75"]);
    assert_eq!(rates, ["60 Hz=3840x2160@60", "59.94 Hz=3840x2160@59.94", "30 Hz=3840x2160@30"]);
    let [sizes, rates] = picks(&mut s, "1920x1080@144");
    assert_eq!(sizes, ["3840 × 2160=3840x2160@60", "1920 × 1080=1920x1080@144", "800 × 600=800x600@75"]);
    assert_eq!(rates.len(), 3);

    let row = |id: &str, was: &str, now: &str| json!({"id": id, "name": "displays.set_mode", "of": "Dell", "was": was, "now": now, "at": 1e12});
    let rows = json!([
        row("2", "1920 × 1080 at 144 Hz", "1920 × 1080 at 60 Hz"),
        row("1", "3840 × 2160 at 60 Hz", "1920 × 1080 at 60 Hz"),
    ]);
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let titles: Vec<_> = changes(&s).into_iter().map(|e| e.title).collect();
    assert_eq!(titles, ["Displays: Refresh rate", "Displays: Resolution"]);
}

/// A scale by itself says little. How much fits on the display at it is told as if that had fewer pixels.
#[test]
fn a_scale_tells_how_much_fits() {
    let labels = |mode: &str, scales: &str, rotation: &str| -> Vec<String> {
        let row = json!({
            "name": "DP-1", "title": "Dell", "on": true, "mode": mode, "modes": mode, "scale": 2, "scales": scales,
            "rotation": rotation, "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
        });
        let mut s = AppState::default();
        let table = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::DisplaysConnected, serde_json::from_value(table).unwrap());
        let all = displays(&s);
        let pick = all[0].picks.iter().find(|pick| pick.label == "Scale").unwrap();
        pick.options.iter().map(|option| option.label.clone()).collect()
    };
    assert_eq!(
        labels("6016x3384@59.99", "1 1.33 1.57 2 2.67", "0"),
        [
            "1× (6016 × 3384)",
            "1.33× (like 4512 × 2538)",
            "1.57× (like 3840 × 2160)",
            "2× (like 3008 × 1692)",
            "2.67× (like 2256 × 1269)"
        ]
    );
    assert_eq!(labels("3840x2160@60", "2", "90"), ["2× (like 1080 × 1920)"]);
    // One that was set by hand and leaves parts of a point, and a mode that isn't told.
    assert_eq!(labels("1920x1080@60", "1.37", "0"), ["1.37×"]);
    assert_eq!(labels("", "2", "0"), ["2×"]);
}

/// A driver that has a version of its own tells it. Those of the kernel have none.
#[test]
fn a_driver_tells_its_version() {
    let row = |address: &str, driver: &str, version: Option<&str>| json!({"address": address, "name": "Card", "driver": driver, "memory": null, "version": version});
    let rows = [row("1", "amdgpu", None), row("2", "nvidia", Some("590.44.01")), row("3", "", None)];
    let mut s = AppState::default();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::HardwareGraphics, serde_json::from_value(table).unwrap());
    let said: Vec<_> = graphics_drivers(&s).into_iter().map(|e| (e.value, e.alert)).collect();
    let want = [("amdgpu", false), ("nvidia 590.44.01", false), ("No driver", true)];
    assert_eq!(said, want.map(|(value, alert)| (value.to_string(), alert)));
}

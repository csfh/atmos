//! What the lists say, on the made-up machine of the backend.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::json;

use super::super::tests::check;
use super::super::{Item, of};
use super::*;
use crate::hub::Hub;
use crate::metrics::{
    Action, DisplaysConnectedRow, DisplaysLightRow, Metric, Offered, Reading, ServicesSystemRow, State, Value,
};
use crate::pages::{Button, Does, Entry, Mark};
use crate::state::AppState;

#[test]
fn what_was_taken_back_says_so() {
    let mut s = AppState::default();
    let row = |id: &str, name: &str, was: Option<&str>, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1e12 + 1e8 * id.parse::<f64>().unwrap()});
    let rows = [
        row("5", "windows.gaps_in", Some("8"), "5"),
        row("4", "windows.gaps_in", Some("5"), "8"),
        row("3", "windows.blur", Some("true"), "false"),
        row("2", "windows.gaps_in", Some("3"), "5"),
        row("1", "services.stop", None, "sshd.service"),
    ];
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all: Vec<_> = changes(&s).into_iter().map(|e| (e.detail, e.buttons.len())).collect();
    let want = [("8 px → 5 px", 1), ("5 px → 8 px · undone", 0), ("On → Off", 1), ("3 px → 5 px", 1), ("sshd", 0)];
    assert_eq!(all, want.map(|(detail, buttons)| (detail.to_string(), buttons)));
}

/// Something that was chosen and is gone by now is told by the name it had, and what is still there by the one it
/// has.
#[test]
fn what_is_gone_keeps_its_name_in_the_log() {
    let mut s = AppState::default();
    let rows = [
        json!({"id": "2", "name": "audio.output", "at": 2e12, "was": "usb-1", "now": "pci-2", "was_called": "Headset", "now_called": "Speakers"}),
        json!({"id": "1", "name": "audio.output", "at": 1e12, "was": "pci-2", "now": "usb-1", "was_called": "Speakers", "now_called": "Headset"}),
    ];
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all = |s: &AppState| changes(s).into_iter().map(|e| e.detail).collect::<Vec<_>>();
    assert_eq!(all(&s), ["Headset → Speakers", "Speakers → Headset · undone"]);
    let now = json!({"state": "ok", "at": 1, "values": {"": "pci-2"}, "options": [{"value": "pci-2", "label": "Desk speakers"}]});
    s.metrics.put(Metric::AudioOutput, serde_json::from_value(now).unwrap());
    assert_eq!(all(&s), ["Headset → Desk speakers · can't be undone", "Desk speakers → Headset · undone"]);
}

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
fn services_have_the_names_people_use() {
    for (name, title) in [
        ("sshd.service", "sshd"),
        ("app-print\\x2dapplet@autostart.service", "print-applet"),
        ("app-com.mitchellh.ghostty.service", "com.mitchellh.ghostty"),
        ("app-store.service", "app-store"),
        ("wayland-wm@hyprland.desktop.service", "wayland-wm@hyprland.desktop"),
        ("odd\\xzz.service", "odd\\xzz"),
        ("odd\\x2", "odd\\x2"),
        ("odd\\xé", "odd\\xé"),
    ] {
        assert_eq!(service_title(name), title);
    }
    for (name, about, said) in [
        ("limine-sync.service", "[limine-sync.service] copies boot entries", "Copies boot entries"),
        ("limine-sync.service", "[limine-sync]: copies boot entries", "Copies boot entries"),
        ("limine-sync.service", "[other.service] copies boot entries", "[other.service] copies boot entries"),
        ("gamemoded.service", "gamemoded", ""),
        ("one.service", "[one.service]", ""),
        ("cups.service", "CUPS Scheduler", "CUPS Scheduler"),
        ("odd.service", "[odd", "[odd"),
    ] {
        assert_eq!(service_about(name, about), said);
    }
    let said = ["running", "dead", "not running", "exited", "start-pre", "stop-sigterm", "auto-restart"].map(doing);
    let want = ["Running", "Not running", "Not running", "Finished", "Starting", "Stopping", "Restarting"];
    assert_eq!(said, want);
}

/// The backend's own made-up machine, so the rows are what atmosd sends.
pub fn machine() -> AppState {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let all: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut s = AppState::default();
    for (name, reading) in all {
        let mut reading = reading;
        reading["state"] = json!(if reading.get("reason").is_some() { "unavailable" } else { "ok" });
        reading["at"] = json!(1);
        let reading: Reading = serde_json::from_value(reading).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(reading.state != State::Pending);
        s.metrics.put(Metric::from_name(&name).unwrap(), reading);
    }
    s
}

/// What stands out is what the sidebar counts. A reading that failed is told as well, in the words
/// of its page, below what is wrong with the machine.
#[test]
fn what_cannot_be_read_is_no_alarm() {
    let why = "the counters did not advance";
    let all = [("cpu.thread.usage", why), ("cpu.usage", why), ("sensors.fans", why), ("disk sda", "it is failing")];
    let rows = all.iter().map(|(name, reason)| json!({"name": name, "reason": reason})).collect();
    let mut s = AppState::default();
    s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, state: State::Ok, ..Reading::default() });
    let told = problems(&s);
    let said: Vec<_> = told.iter().map(|e| (e.title.as_str(), e.detail.as_str(), e.alert)).collect();
    let quiet = "Couldn't be read: the counters did not advance.";
    let want = [
        ("Disks: sda", "It is failing", true),
        ("Monitor: Processor threads", quiet, false),
        ("Monitor: Processor usage", quiet, false),
        ("Monitor: Fans", quiet, false),
    ];
    assert_eq!(said, want);
    assert_eq!(told.iter().filter(|e| e.alert).count(), super::super::troubles(&s));
    assert!(told.iter().all(|e| e.leads.is_some()));
}

/// A part of the desktop says what it is for, and what stops with it before it is ended. Of two of one name, the
/// numbers come first.
#[test]
fn parts_of_the_desktop_say_what_they_are_for() {
    let mut s = machine();
    let program = |pid: &str, name: &str| json!({"pid": pid, "name": name, "cpu": 1, "memory": 1, "user": "me", "own": true, "parts": 1, "app": "", "icon": ""});
    let rows = json!([
        program("1", "pipewire"),
        program("2", "Xwayland"),
        program("3", "Xwayland"),
        program("4", "Hyprland"),
        program("5", "vim"),
        program("6", "systemd"),
        {"pid": "7", "name": "systemd", "cpu": 1, "memory": 1, "user": "root", "own": false, "parts": 1, "app": "", "icon": ""},
        {"pid": "8", "name": "fwupd", "cpu": 1, "memory": 1, "user": "root", "own": false, "parts": 1, "app": "", "icon": "", "about": "Firmware update daemon"},
        {"pid": "9", "name": "python3", "cpu": 1, "memory": 1, "user": "me", "own": true, "parts": 1, "app": "", "icon": "", "about": "runs http.server"},
        {"pid": "10", "name": "python3", "cpu": 1, "memory": 1, "user": "me", "own": true, "parts": 1, "app": "", "icon": "", "about": "runs backup.py"}
    ]);
    let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::SystemProcesses, rows);
    let all = processes(&s);
    let said: Vec<_> = all.iter().map(|e| &*e.detail).collect();
    let twice = ["Process 2 · Games and old apps", "Process 3 · Games and old apps"];
    assert_eq!(said[..3], ["Sound and recording · process 1", twice[0], twice[1]]);
    assert_eq!(said[3..5], ["Window manager · process 4", "Process 5"]);
    assert_eq!(said[5..7], ["Your services · process 6", "System services · process 7 · root"]);
    assert_eq!(said[7], "Firmware update daemon · process 8 · root");
    assert_eq!(said[8..], ["Runs http.server · process 9", "Runs backup.py · process 10"]);
    let asks = |i: usize| {
        let entry: &Entry = &all[i];
        entry.buttons.iter().map(|b| b.confirm.clone().unwrap()).collect::<Vec<_>>()
    };
    for (i, what) in [(0, "restart audio on the Sound page"), (1, "All of them close"), (3, "The desktop closes")] {
        assert!(asks(i).len() == 2 && asks(i).iter().all(|text| text.contains(what)), "{:?}", asks(i));
    }
    assert!(asks(4)[0].starts_with("Process 5 is asked to close"), "{:?}", asks(4));
}

/// However many threads a program keeps busy, its load has room in a narrow window.
#[test]
fn a_heavy_load_is_told_in_few_letters() {
    let load = |cpu: f64| {
        let mut s = machine();
        let rows = json!([{"pid": "1", "name": "a", "cpu": cpu, "memory": 1, "user": "me", "own": true, "parts": 1, "app": "", "icon": ""}]);
        let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::SystemProcesses, rows);
        processes(&s).remove(0).value
    };
    assert_eq!([0.04, 7.25, 99.94].map(load), ["0.0%", "7.2%", "99.9%"]);
    assert_eq!([99.96, 104.4, 2613.6].map(load), ["100%", "104%", "2614%"]);
}

#[test]
fn a_problem_is_called_what_its_page_calls_it() {
    let mut s = machine();
    let titles = |s: &AppState| problems(s).into_iter().map(|e| (e.title, e.detail)).collect::<Vec<_>>();
    let said = |title: &str, detail: &str| (title.to_string(), detail.to_string());
    let failed = "This service failed";
    let failing = "Old is failing. Back up “My stick” soon.";
    let disks = [said("Disks: My stick", "99% full · 10 B free"), said("Disks: sda", failing)];
    assert_eq!(titles(&s)[..2], disks);
    assert_eq!(titles(&s)[2..], [said("sys-bad", failed), said("usr-bad", failed)]);
    let rows = json!([
        {"name": "Hyprland 1", "reason": "line 3"},
        {"name": "Hyprland 2", "reason": "line 4"},
        {"name": "Hyprland input.lua:12", "reason": "unknown config key 'a'", "file": "/home/user/.config/hypr/input.lua"},
        {"name": "Hyprland /usr/share/a.lua:3", "reason": "unknown config key 'a'"},
        {"name": "Hyprland hyprland.conf", "reason": "Unclosed category at EOF"},
        {"name": "disks.drives", "reason": "no answer"},
        {"name": "idle.lock", "reason": "no answer"},
    ]);
    let rows: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::DiagnosticsProblems, rows);
    let titles: Vec<_> = titles(&s).into_iter().map(|(title, _)| title).collect();
    let want = [
        "Hyprland's configuration",
        "Hyprland's configuration (2)",
        "Hyprland: input.lua, line 12",
        "Hyprland: /usr/share/a.lua, line 3",
        "Hyprland: hyprland.conf",
        "Disks: Drives",
        "Idle: Lock the screen after",
    ];
    assert_eq!(titles, want);
    // What is the user's own can be opened from there.
    let buttons = |e: &Entry| e.buttons.iter().map(|b| b.label.clone()).collect::<Vec<_>>();
    let all = problems(&s);
    assert_eq!(
        (buttons(&all[2]), buttons(&all[3])),
        (vec!["Ignore".into(), "Edit".into()], vec!["Ignore".to_string()])
    );
}

#[test]
fn a_service_in_trouble_shows_its_log() {
    let buttons = |state: &str, running, failed| {
        let r = ServicesSystemRow {
            name: "a.service".into(),
            about: String::new(),
            state: state.into(),
            running,
            failed,
            at_start: true,
            can_enable: true,
        };
        service(false, r).buttons.into_iter().map(|b| b.label).collect::<Vec<_>>()
    };
    assert_eq!(buttons("failed", false, true), ["Log", "Start"]);
    assert_eq!(buttons("auto-restart", false, false), ["Log", "Stop"]);
    assert_eq!(buttons("running", true, false), ["Restart", "Stop"]);
    assert_eq!(buttons("dead", false, false), ["Start"]);
}

#[test]
fn what_is_chosen_by_its_looks_has_a_name_too() {
    for (metric, name) in [
        (Metric::AppearanceTheme, "Appearance: Theme"),
        (Metric::AppearanceWallpaper, "Appearance: Wallpaper"),
        (Metric::AppearanceAccent, "Appearance: Accent color"),
    ] {
        assert_eq!(setting(metric.name()), name);
    }
}

#[test]
fn changes_are_told_in_the_words_of_the_pages() {
    let mut s = AppState::default();
    let row = |id: usize, name: &str, was: &str, now: &str, at: u32| json!({"id": id.to_string(), "name": name, "was": was, "now": now, "at": f64::from(at) * 1000.0});
    let rows = json!([
        // A slider, step by step, and once more after a while.
        row(9, "audio.volume", "50", "55", 1003),
        row(8, "audio.volume", "45", "50", 1002),
        row(7, "audio.volume", "40", "45", 1001),
        row(6, "audio.volume", "10", "40", 500),
        // There and back again, and one that was tried after a longer look.
        row(5, "idle.lock", "600", "300", 402),
        row(4, "idle.lock", "300", "600", 401),
        row(3, "windows.blur", "false", "true", 302),
        row(2, "windows.blur", "true", "false", 301),
        row(1, "defaults.browser", "chromium", "brave-origin", 200),
        row(0, "appearance.wallpaper", "/a/1-the-sea.png", "/b/42.jpg", 100),
    ]);
    let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::AtmosChanges, rows);
    let all = changes(&s);
    let said: Vec<_> = all.iter().map(|e| (e.key.as_str(), e.detail.as_str())).collect();
    let want = [
        ("9", "40% → 55%"),
        ("6", "10% → 40% · changed since"),
        ("4", "Back to 5 min · 2 changes"),
        ("2", "Back to On · 2 changes"),
        ("1", "Chromium → Brave Origin"),
        ("0", "The Sea → 42"),
    ];
    assert_eq!(said, want);
    assert!(matches!(&all[0].buttons[0].does, Does::Set(_, Value::Number(v)) if *v == 40.0), "all of it is taken back");
    let page = |i: usize| all[i].mark.clone().unwrap();
    assert_eq!((page(0), page(4)), (Mark::Page(Hub::Sound), Mark::Page(Hub::Defaults)));
}

/// The update channel in use says so, and the others can be switched to, after a question.
#[test]
fn an_update_channel_is_switched_to() {
    let shown = |now: &str, all: &[&str]| -> Vec<(String, String, Option<String>)> {
        let mut s = AppState::default();
        let rows: Vec<_> = all.iter().map(|id| json!({"id": id, "on": *id == now})).collect();
        let rows = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SystemChannels, serde_json::from_value(rows).unwrap());
        let title = |e: &Entry| {
            let button = e.buttons.first()?;
            assert!(button.confirm.as_ref().is_some_and(|asked| asked.contains("password")));
            button.title.clone()
        };
        super::channels(&s).iter().map(|e| (e.title.clone(), e.value.clone(), title(e))).collect()
    };
    let row = |name: &str, value: &str, asks: Option<&str>| (name.into(), value.into(), asks.map(Into::into));
    let want = [
        row("Stable", "In use", None),
        row("Release candidate", "", Some("Switch to the release candidate channel?")),
        row("Edge", "", Some("Switch to the edge channel?")),
    ];
    assert_eq!(shown("stable", &["stable", "rc", "edge"]), want);
    // Without knowing which it is, each can be chosen.
    assert!(shown("unknown", &["stable", "rc", "edge"]).iter().all(|(_, _, asks)| asks.is_some()));
    assert_eq!(shown("dev", &["stable", "rc", "edge", "dev"])[3], row("Development", "In use", None));
}

/// There is no way back to what isn't there any more. A clock format of one's own only isn't in the menu.
#[test]
fn what_is_gone_is_not_offered_again() {
    let shown = |metric: Metric, options: &[&str]| {
        let mut s = AppState::default();
        let row = json!({"id": "1", "name": metric.name(), "was": "old", "now": "new", "was_called": "Headset", "at": 1000.0});
        let rows = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::AtmosChanges, serde_json::from_value(rows).unwrap());
        let options: Vec<_> = options.iter().map(|value| Offered::new(*value, value.to_uppercase())).collect();
        s.metrics.put(metric, Reading { state: State::Ok, options, ..Reading::default() });
        let one = changes(&s).remove(0);
        (joined(&[&one.detail, &one.exact]), one.buttons.len())
    };
    let output = Metric::AudioOutput;
    assert_eq!(shown(output, &["new"]), ("Headset → NEW · can't be undone · Headset is no longer available".into(), 0));
    assert_eq!(shown(output, &["new", "old"]), ("OLD → NEW".into(), 1));
    assert_eq!(shown(output, &[]).1, 1, "nobody knows yet");
    assert_eq!(shown(Metric::BarClock, &["new"]).1, 1);
    let paper = shown(Metric::AppearanceWallpaper, &["new"]);
    assert_eq!(paper, ("Headset → NEW · can't be undone · Headset isn't in the current theme".into(), 0));
}

/// Who tries one theme after the other gets one row for it, which tells all of them and takes them back at once.
#[test]
fn what_was_tried_is_one_change() {
    let row = |id: usize, name: &str, was: &str, now: &str, minute: f64| json!({"id": id.to_string(), "name": name, "was": was, "now": now, "at": minute * 60_000.0, "when": "Mon"});
    let put = |rows: serde_json::Value| {
        let mut s = AppState::default();
        let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::AtmosChanges, rows);
        changes(&s)
    };
    let theme = "appearance.theme";
    let mut rows = vec![
        row(6, theme, "white", "nord", 109.0),
        row(5, theme, "lupine", "white", 106.0),
        row(4, theme, "gruvbox", "lupine", 103.0),
        // Something else between them, and a longer time.
        row(3, "windows.blur", "true", "false", 102.0),
        row(2, theme, "nord", "gruvbox", 101.0),
        row(1, theme, "lupine", "nord", 90.0),
        // Not where it went on from.
        row(0, theme, "white", "gruvbox", 89.0),
    ];
    let all = put(json!(rows));
    let said: Vec<_> = all.iter().map(|e| (e.key.as_str(), e.detail.as_str(), e.buttons.len())).collect();
    let want = [
        ("4", "Gruvbox → Nord · 3 changes", 1),
        ("3", "On → Off", 1),
        ("2", "Nord → Gruvbox · undone", 0),
        ("1", "Lupine → Nord", 1),
        ("0", "White → Gruvbox · changed since", 0),
    ];
    assert_eq!(said, want);
    assert!(matches!(&all[0].buttons[0].does, Does::Set(_, Value::Text(v)) if v == "gruvbox"));
    assert_eq!((all[0].exact.as_str(), all[1].exact.as_str()), ("Mon: Gruvbox → Lupine → White → Nord", "Mon"));
    assert!(all[0].matches("lupine"), "what was tried is found");
    // Of very many, not all are told.
    let many = (0..30).rev().map(|i| row(i, theme, &format!("t{i}"), &format!("t{}", i + 1), i as f64));
    let all = put(many.collect());
    assert_eq!((all.len(), all[0].detail.as_str()), (1, "T0 → T30 · 30 changes"));
    assert_eq!(all[0].exact, "Mon: T0 → … → T23 → T24 → T25 → T26 → T27 → T28 → T29 → T30");
    // Taken back, it is still the same row, and there is nothing left to undo.
    rows.insert(0, row(7, theme, "nord", "gruvbox", 110.0));
    let all = put(json!(rows));
    assert_eq!((all[0].key.as_str(), all[0].detail.as_str()), ("4", "Back to Gruvbox · 4 changes"));
    assert!(all[0].buttons.is_empty());
}

/// Omarchy has a menu for themes, and the volume has keys. To undo a change from before that would skip it.
#[test]
fn what_was_changed_outside_atmos_counts_too() {
    let row = |id: &str, name: &str, was: &str, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1e12, "when": "Mon"});
    let rows = json!([
        row("theme", "appearance.theme", "white", "nord"),
        row("volume", "audio.volume", "30", "50"),
        row("blur", "windows.blur", "true", "false"),
    ]);
    let told = |now: &[(Metric, Value)]| {
        let mut s = AppState::default();
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        for (metric, value) in now {
            let values = [(String::new(), value.clone())].into();
            s.metrics.put(*metric, Reading { state: State::Ok, values, ..Reading::default() });
        }
        let end = |e: &Entry| (e.key.clone(), e.detail.rsplit(" · ").next().unwrap().to_string(), e.buttons.len());
        changes(&s).iter().map(end).filter(|(_, _, buttons)| *buttons == 0).map(|(key, end, _)| (key, end)).collect()
    };
    let ends = |all: &[(&str, &str)]| all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    let none: Vec<(String, String)> = told(&[]);
    assert!(none.is_empty(), "before anything is read, the log is what there is: {none:?}");
    let as_logged = [
        (Metric::AppearanceTheme, Value::Text("nord".into())),
        (Metric::AudioVolume, Value::Number(50.2)),
        (Metric::WindowsBlur, Value::Flag(false)),
    ];
    assert_eq!(told(&as_logged), none);
    let others = [
        (Metric::AppearanceTheme, Value::Text("kanagawa".into())),
        (Metric::AudioVolume, Value::Number(80.0)),
        (Metric::WindowsBlur, Value::Flag(true)),
    ];
    assert_eq!(told(&others), ends(&[("theme", "changed since"), ("volume", "changed since"), ("blur", "undone")]));
}

/// What came after a change is undone before it, or undoing the change would skip that: step by step it goes back
/// to how it was at first.
#[test]
fn changes_are_undone_from_the_latest() {
    let hour = |n: usize| n as f64 * 3_600_000.0;
    let mut log = vec![("clear", "glassy"), ("solid", "clear"), ("glassy", "solid")];
    log.reverse();
    let mut now = "glassy".to_string();
    let mut been = Vec::new();
    // Each is logged as it is undone, like any other change.
    for _ in 0..3 {
        let mut s = AppState::default();
        let row = |(id, (was, now)): (usize, &(&str, &str))| json!({"id": id.to_string(), "name": "bar.background", "was": was, "now": now, "at": hour(id)});
        let rows: Vec<_> = log.iter().enumerate().map(row).rev().collect();
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        let all = changes(&s);
        for entry in &all {
            let told = entry.detail.ends_with("undone") || entry.detail.ends_with("changed since");
            assert_eq!(entry.buttons.is_empty(), told, "{}", entry.detail);
        }
        // The first three are what was done, below what undid them.
        let next = all.iter().filter(|e| e.key.parse::<usize>().unwrap() < 3).find(|e| !e.buttons.is_empty()).unwrap();
        let Does::Set(_, Value::Text(to)) = &next.buttons[0].does else { panic!("{}", next.detail) };
        let to: &'static str = ["glassy", "solid", "clear"].into_iter().find(|at| at == to).unwrap();
        let from: &'static str = ["glassy", "solid", "clear"].into_iter().find(|at| *at == now).unwrap();
        been.push(to);
        log.push((from, to));
        now = to.into();
    }
    assert_eq!(been, ["clear", "solid", "glassy"]);
}

/// What was changed on one of several displays can be taken back, as the settings can.
#[test]
fn changes_of_a_display_can_be_taken_back() {
    let mut s = AppState::default();
    let display = |name: &str, title: &str| {
        json!({
            "name": name, "title": title, "on": true, "mode": "3840x2160@60", "modes": "3840x2160@60 1920x1080@60",
            "scale": 2, "scales": "1 1.5 2", "rotation": "0", "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
        })
    };
    let put = |s: &mut AppState, metric, rows: serde_json::Value| {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    };
    put(
        &mut s,
        Metric::DisplaysConnected,
        json!([display("eDP-1", "Built-in"), display("DP-1", "Dell"), display("DP-2", "Dell")]),
    );
    let row = |id: i32, name: &str, now: &str, at: f64| json!({"id": id.to_string(), "name": format!("displays.set_{name}"), "now": now, "at": 1e12 + at * 1000.0});
    put(
        &mut s,
        Metric::AtmosChanges,
        json!([
            // Three steps of one slider, the middle one read a little lower than it was set.
            row(9, "brightness", "Dell (DP-2): 49% → 40%", 903.0),
            row(8, "brightness", "Dell (DP-2): 60% → 50%", 902.0),
            row(7, "brightness", "Built-in: 80% → 70%", 901.0),
            row(6, "scale", "Dell (DP-1): taken back", 800.0),
            row(5, "scale", "Dell (DP-1): 2× → 1.5×", 790.0),
            row(4, "scale", "Dell (DP-1): 1× → 2×", 600.0),
            row(3, "mode", "Built-in: 1920 × 1080 at 60 Hz → 3840 × 2160 at 60 Hz", 500.0),
            row(2, "rotation", "Built-in: 90° → 0°", 400.0),
            row(1, "scale", "Gone: 1× → 2×", 300.0),
        ]),
    );
    let all = changes(&s);
    let said: Vec<_> = all
        .iter()
        .map(|e| {
            let back = e.buttons.first().map(|button| match &button.does {
                Does::Run(call) => {
                    format!("{} {}", call.action.name(), json!(call.args.iter().cloned().collect::<BTreeMap<_, _>>()))
                }
                _ => panic!("{}", e.detail),
            });
            (e.detail.as_str(), back.unwrap_or_default())
        })
        .collect();
    let run = |name: &str, args: serde_json::Value| format!("displays.set_{name} {args}");
    let want = [
        ("Dell (DP-2): 60% → 40%", run("brightness", json!({"display": "DP-2", "brightness": 60.0}))),
        ("Built-in: 80% → 70%", run("brightness", json!({"display": "eDP-1", "brightness": 80.0}))),
        ("Dell (DP-1): taken back", String::new()),
        ("Dell (DP-1): 2× → 1.5× · undone", String::new()),
        ("Dell (DP-1): 1× → 2×", run("scale", json!({"display": "DP-1", "scale": "1"}))),
        (
            "Built-in: 1920 × 1080 at 60 Hz → 3840 × 2160 at 60 Hz",
            run("mode", json!({"display": "eDP-1", "mode": "1920x1080@60"})),
        ),
        ("Built-in: 90° → None", run("rotation", json!({"display": "eDP-1", "rotation": "90"}))),
        // It isn't connected any more.
        ("Gone: 1× → 2×", String::new()),
    ];
    assert_eq!(said, want);
}

#[test]
fn all_that_atmosd_logs_has_a_name() {
    let tried = include_str!("../../../backend/internal/metrics/testdata/changes.txt");
    let mut logged = 0;
    for change in tried.split("## ").filter(|change| change.contains("\nlogs: ")) {
        let name = change.split_whitespace().next().unwrap();
        assert!(Action::from_name(name).and_then(crate::pages::deed).is_some(), "{name}");
        logged += 1;
    }
    assert!(logged > 20, "{logged}");

    let mut s = AppState::default();
    let rows = json!([
        {"id": "4", "name": "services.stop", "was": null, "now": "dbus-broker.service (system)", "at": 4},
        {"id": "3", "name": "services.enable", "was": null, "now": "app-print\\x2dapplet@autostart.service (user)", "at": 3},
        {"id": "2", "name": "services.stop", "was": null, "now": "app-print\\x2dapplet@autostart.service", "at": 2},
        {"id": "1", "name": "displays.arrange", "was": null, "now": "", "at": 1},
    ]);
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all = changes(&s);
    let said: Vec<_> = all.iter().map(|e| (e.title.as_str(), e.detail.as_str(), e.buttons.len())).collect();
    let expected = [
        ("Services: Stopped", "dbus-broker · system service", 0),
        ("Services: Starts automatically", "print-applet · your service", 0),
        ("Services: Stopped", "print-applet", 0),
        ("Displays: Arrangement", "", 0),
    ];
    assert_eq!(said, expected);
    assert_eq!(all[0].mark, Some(Mark::Page(Hub::Services)));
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

/// Or a list would move as it is read.
#[test]
fn whether_a_list_has_marks_is_known_before_it_is_read() {
    let s = machine();
    for list in Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items) {
        let Item::List(list) = list else { continue };
        for entry in list.entries(&s).iter() {
            assert_eq!(entry.mark.is_some(), list.table().is_some_and(crate::pages::marked), "{}", entry.key);
        }
    }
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

#[test]
fn a_shortcut_is_found_by_its_keys() {
    let all = own_shortcuts(&AppState::default());
    let found: Vec<_> = all.iter().filter(|e| e.matches("ctrl j")).map(|e| e.title.as_str()).collect();
    assert_eq!(found, ["Next page"]);
    // As shortcuts are mostly typed.
    for typed in ["ctrl+j", "ctrl + j"] {
        assert!(all.iter().filter(|e| e.matches(typed)).map(|e| &e.title).eq(["Next page"]), "{typed}");
    }
}

#[test]
fn a_large_list_is_made_once_for_each_reading() {
    let mut s = machine();
    // atmosd has no log of a machine that is made up.
    let row = |id: &str, name: &str| json!({"id": id, "at": 1000, "name": name, "was": "true", "now": "false"});
    let log = json!({"state": "ok", "at": 1, "rows": [row("2", "windows.blur"), row("1", "windows.shadow")]});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(log).unwrap());
    let items = Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items);
    let lists = items.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
    let kept: Vec<_> = lists.filter(|list| list.kept).collect();
    assert!(kept.len() >= 7);
    // Several are kept at once, as a page may have more than one.
    let first: Vec<_> = kept.iter().map(|list| list.entries(&s)).collect();
    assert!(kept.iter().zip(&first).all(|(list, all)| Rc::ptr_eq(all, &list.entries(&s))));
    for list in kept {
        let table = list.table().unwrap();
        let all = list.entries(&s);
        assert!(!all.is_empty() && Rc::ptr_eq(&all, &list.entries(&s)), "{table:?}");
        // So is the text that they are searched by.
        assert!(all.iter().all(|e| e.matches(&e.title.to_lowercase())));
        assert!(list.entries(&s).iter().all(|e| e.sought.get().is_some()), "{table:?}");

        // All that its rows say is in its readings.
        let mut alone = AppState::default();
        // Those that the log is about are read with it.
        let logged: &[Metric] =
            if table == Metric::AtmosChanges { &[Metric::WindowsBlur, Metric::WindowsShadow] } else { &[] };
        for &metric in list.metrics.iter().chain(logged) {
            alone.metrics.put(metric, s.metrics.get(metric).clone());
        }
        let said = |all: &[Entry]| {
            let said = all.iter().map(|e| (e.name(), e.detail.clone(), e.value.clone(), e.work_keys().collect()));
            said.collect::<Vec<(_, _, _, Vec<_>)>>()
        };
        assert_eq!(said(&all), said(&list.entries(&alone)), "{table:?}");

        // Any of them can change what they say.
        for &metric in list.metrics {
            let before = list.entries(&s);
            s.metrics.put(metric, s.metrics.get(metric).clone());
            assert!(!Rc::ptr_eq(&before, &list.entries(&s)), "{table:?} by {metric:?}");
        }

        let mut next = s.metrics.get(table).clone();
        // The last of the shortcuts is told with another of the same keys.
        let last = if table == Metric::KeysShortcuts { 1 } else { next.rows.len() - 1 };
        next.rows.remove(last);
        s.metrics.put(table, next);
        assert_eq!(list.entries(&s).len(), all.len() - 1, "{table:?}");
    }
}

#[test]
fn every_row_can_do_what_it_offers() {
    let mut s = machine();
    let changes = json!([
        {"id": "2", "at": 1.0, "name": "audio.volume", "was": "30", "now": "40"},
        {"id": "1", "at": 1.0, "name": "bluetooth.pair", "now": "00"},
    ]);
    s.metrics.put(
        Metric::AtmosChanges,
        Reading { rows: changes.as_array().unwrap().clone(), state: State::Ok, ..Reading::default() },
    );
    for &hub in Hub::ALL {
        for item in of(hub).iter().flat_map(|section| section.items) {
            let Item::List(list) = item else { continue };
            let rows = (list.rows)(&s);
            let name = list.table().map_or("this window", Metric::name);
            let read =
                list.table().is_none_or(|t| !(s.metrics.get(t).rows.is_empty() && s.metrics.get(t).values.is_empty()));
            assert_eq!(!rows.is_empty(), read, "{name}");
            let mut keys = std::collections::BTreeSet::new();
            for row in rows {
                assert!(keys.insert(row.key.clone()), "{name} has {} twice", row.key);
                assert!(!row.title.is_empty(), "{name}: {} has no title", row.key);
                for button in &row.buttons {
                    check(button, name);
                }
                let calls = row.switch.iter().map(|(label, _, call)| (*label, call.clone()));
                let picked = row.picks.iter().flat_map(|p| p.options.iter().map(|o| (p.label, (p.choose)(&o.value))));
                for (label, call) in calls.chain(picked) {
                    assert!(call.subject().is_some(), "{name}: {label} doesn't show at once what was chosen");
                    check(&Button::run(label, call), name);
                }
                if let Some((.., call)) = &row.switch {
                    assert_eq!(call.subject(), call.opposite().subject(), "{name}");
                }
                for pick in &row.picks {
                    let mut subjects: Vec<_> = pick.options.iter().map(|o| (pick.choose)(&o.value).subject()).collect();
                    subjects.dedup();
                    assert_eq!(subjects.len(), 1, "{name}: {}", pick.label);
                    // One that adds something has nothing chosen.
                    let chosen = row.key == "add" || pick.options.iter().any(|o| o.value == pick.now);
                    assert!(chosen, "{name}: {} isn't offered", pick.now);
                }
            }
        }
    }
}

#[test]
fn a_change_can_be_taken_back() {
    let mut s = AppState::default();
    let rows = json!([{"id": "1", "at": 1.0, "name": "audio.muted", "was": "false", "now": "true"}]);
    s.metrics.put(Metric::AtmosChanges, Reading { rows: rows.as_array().unwrap().clone(), ..Reading::default() });
    let row = &changes(&s)[0];
    assert_eq!((row.title.as_str(), row.detail.as_str()), ("Sound: Mute", "Off → On"));
    assert!(matches!(&row.buttons[0].does, Does::Set(Metric::AudioMuted, crate::metrics::Value::Flag(false))));
}

/// What single displays go back to, in an order that works, and only if nobody has changed them since.
#[test]
fn displays_go_back() {
    let changed = |name: &str, display: &str, was: &str, now: &str| {
        let (display, was, now) = (display.into(), was.into(), now.into());
        DisplayChanged { name: name.into(), display, was, now }
    };
    let display = |name: &str, title: &str| -> DisplaysConnectedRow {
        serde_json::from_value(json!({
            "name": name, "title": title, "on": true, "focused": false, "x": 0, "y": 0, "width": 1920,
            "height": 1080, "mode": "1920x1080@60", "modes": "3840x2160@60 1920x1080@60", "scale": 2,
            "scales": "1 2", "rotation": "90",
        }))
        .unwrap()
    };
    let all = [display("eDP-1", "Built-in display"), display("DP-1", "Dell"), display("DP-2", "Dell")];
    let light =
        [("eDP-1", 41.0), ("DP-1", 80.0)].map(|(name, v)| DisplaysLightRow { name: name.into(), brightness: v });
    let (backs, gone) = displays_back(
        &[
            changed("displays.set_brightness", "Built-in display", "62%", "40%"),
            changed("displays.set_brightness", "Dell (DP-1)", "62%", "40%"),
            // Only the larger resolution offers it.
            changed("displays.set_scale", "Dell (DP-2)", "1.5×", "2×"),
            changed("displays.set_mode", "Dell (DP-2)", "3840 × 2160 at 60 Hz", "1920 × 1080 at 60 Hz"),
            changed("displays.set_rotation", "Dell (DP-1)", "90°", "90°"),
            changed("displays.set_rotation", "Built-in display", "0°", "180°"),
            changed("displays.set_scale", "Eizo", "1×", "2×"),
            changed("services.start", "Dell (DP-1)", "a", "b"),
        ],
        &all,
        &light,
    );
    let said: Vec<_> = backs.iter().map(|(what, call)| format!("{what} | {}", call.request()["value"])).collect();
    assert_eq!(
        said,
        [
            r#"set the resolution of Dell (DP-2) back from 1920 × 1080 at 60 Hz to 3840 × 2160 at 60 Hz | {"display":"DP-2","mode":"3840x2160@60"}"#,
            r#"set the scale of Dell (DP-2) back from 2× to 1.5× | {"display":"DP-2","scale":"1.5"}"#,
            r#"set the brightness of Built-in display back from 41% to 62% | {"brightness":62.0,"display":"eDP-1"}"#,
        ]
    );
    assert_eq!(gone, ["Eizo is not connected, so its scale can't be set back to 1×."]);
}

/// A new arrangement is told in words, and taken back while the same displays are there.
#[test]
fn an_arrangement_can_be_taken_back() {
    let display = |name: &str, title: &str, x: i32, width: i32| {
        json!({
            "name": name, "title": title, "on": true, "focused": false, "x": x, "y": 0, "width": width,
            "height": 1000, "mode": "", "modes": "", "scale": 1, "scales": "1", "rotation": "0",
        })
    };
    let both = [display("DP-1", "Dell", 0, 2000), display("eDP-1", "Built-in display", 2000, 1000)];
    let change = |id: i32, now: &str| json!({"id": id.to_string(), "name": "displays.arrange", "now": now, "at": id});
    let log = [
        change(6, "Displays: DP-1=0x0 eDP-1=0x-1000 → DP-1=0x0 eDP-1=2000x0"),
        change(5, "Displays: taken back"),
        change(4, "Displays: DP-1=0x0 eDP-1=0x-1000 → DP-1=0x0 eDP-1=9x-1000"),
        change(3, "Displays: DP-1=1000x0 eDP-1=0x0 → DP-1=0x0 eDP-1=0x-1000"),
        // As it was logged once.
        change(2, "Taken back"),
        change(1, ""),
    ];
    let said = |displays: &[serde_json::Value]| {
        let mut s = AppState::default();
        for (metric, rows) in [(Metric::DisplaysConnected, displays), (Metric::AtmosChanges, &log)] {
            s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        }
        let back = |b: &Button| match &b.does {
            Does::Run(call) => call.request()["value"]["layout"].as_str().unwrap().to_string(),
            _ => panic!("{}", b.label),
        };
        changes(&s)
            .iter()
            .map(|e| (e.detail.clone(), e.buttons.first().map(back).unwrap_or_default()))
            .collect::<Vec<_>>()
    };
    let want = [
        ("Built-in display above Dell → Dell left of Built-in display", "DP-1=0x0 eDP-1=0x-1000"),
        ("Taken back", ""),
        ("Built-in display above Dell, moved along · changed since", ""),
        ("Built-in display left of Dell → Built-in display above Dell · changed since", ""),
        ("Taken back", ""),
        ("", ""),
    ];
    assert_eq!(said(&both), want.map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(said(&both[..1]).iter().all(|(_, back)| back.is_empty()), "one is gone");

    let rows = |all: &[serde_json::Value]| -> Vec<DisplaysConnectedRow> {
        all.iter().map(|row| serde_json::from_value(row.clone()).unwrap()).collect()
    };
    let to = |now: &str| DisplayChanged {
        name: "displays.arrange".into(),
        display: "Displays".into(),
        was: "DP-1=1000x0 eDP-1=0x0".into(),
        now: now.into(),
    };
    let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x0")], &rows(&both), &[]);
    assert_eq!(backs[0].0, "arrange the displays as before: Built-in display left of Dell");
    assert_eq!(backs[0].1.request()["value"], json!({"layout": "DP-1=1000x0 eDP-1=0x0"}));
    assert!(gone.is_empty());
    // Somebody has moved them since, or one is gone.
    let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x5")], &rows(&both), &[]);
    assert!(backs.is_empty() && gone.is_empty());
    let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x0")], &rows(&both[..1]), &[]);
    assert!(backs.is_empty() && gone.len() == 1);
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

#[test]
fn a_widget_says_what_it_shows() {
    let mut s = AppState::default();
    let row = |id: &str, about: &str, replaces: &str| json!({"id": id, "name": "", "about": about, "replaces": replaces, "on": true, "section": "left", "at": 0, "own": false});
    let rows = [
        row("omarchy.clock", "Date/time label", ""),
        row("omarchy.new", "Something new.", ""),
        row("me.clock", "Date/time label", "Clock"),
        row("me.shelf", "Holds files.", ""),
    ];
    s.metrics.put(Metric::BarWidgets, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let said: Vec<_> = widgets(&s).into_iter().map(|e| e.detail).collect();
    assert_eq!(said, ["Time and date, with a calendar", "Something new", "Replaces the widget Clock", "Holds files"]);

    // What is in the drawer of the tray can't be seen without that.
    let in_drawer = |tray: bool| {
        let row = |id: &str, on: bool, section: &str| json!({"id": id, "name": "", "about": "Mail", "replaces": "", "on": on, "section": section, "at": 0, "own": false});
        let rows = [row("omarchy.tray", tray, "right"), row("me.mail", true, "tray")];
        let mut s = AppState::default();
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::BarWidgets, table);
        widgets(&s).pop().unwrap().detail
    };
    assert_eq!(in_drawer(true), "In the system tray · Mail");
    assert_eq!(in_drawer(false), "Not visible while System tray is off");
}

/// What is on or off is told by what was done, and goes back by the opposite, while it still is so.
#[test]
fn what_was_switched_can_be_switched_back() {
    let mut s = AppState::default();
    let app = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "command": "", "comment": "", "source": "", "icon": "", "on": on, "at_login": on});
    let row = |id: i32, name: &str, now: &str| json!({"id": id.to_string(), "name": name, "now": now, "at": id});
    let agent = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "connected": on, "icon": "", "can_connect": true});
    let widget = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "about": "", "replaces": "", "on": on, "section": "", "at": 0, "own": false});
    let hook = |path: &str, on: bool| json!({"path": path, "name": "20-show.sh", "event": "font-set", "on": on});
    for (metric, rows) in [
        (Metric::AgentsInstalled, vec![agent("grok", "Grok", false), agent("pi", "Pi", false)]),
        (Metric::AppsStartup, vec![app("tray", "Tray", true), app("a", "Twice", true), app("b", "Twice", true)]),
        (Metric::AppsInstalled, vec![app("firefox", "Firefox", false), app("tray", "Tray", true)]),
        (Metric::HooksScripts, vec![hook("font-set.d/20-show.sh.sample", false)]),
        (Metric::BarWidgets, vec![widget("omarchy.clock", "Clock", false)]),
        (Metric::DiagnosticsCrashes, vec![json!({"name": "paint", "path": "", "times": 0, "notify": false})]),
        (
            Metric::AtmosChanges,
            vec![
                row(12, "diagnostics.notify_crashes", "paint: Off"),
                row(11, "bar.set_widget", "Clock: Off"),
                row(10, "bar.set_widget", "Gone: On"),
                row(9, "agents.connect", "Grok: Off"),
                row(8, "agents.connect", "Grok: On"),
                // Somebody has disconnected it since.
                row(7, "agents.connect", "Pi: On"),
                row(6, "apps.set_startup", "Tray: On"),
                row(5, "apps.set_startup", "Firefox: Off"),
                row(4, "apps.set_startup", "Twice: On"),
                row(3, "hooks.set", "font-set.d/20-show.sh: Off"),
                row(2, "hooks.set", "font-set.d/20-show.sh.sample: On"),
                row(1, "environment.set", "MODE: On"),
            ],
        ),
    ] {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    }
    let back = |b: &Button| match &b.does {
        Does::Run(call) => call.request()["value"].to_string(),
        _ => panic!("{}", b.label),
    };
    let said: Vec<_> = changes(&s)
        .into_iter()
        .map(|e| format!("{} | {} | {}", e.title, e.detail, e.buttons.first().map(back).unwrap_or_default()))
        .collect();
    let want = [
        r#"Diagnostics: Crash notifications turned off | paint | {"name":"paint","on":true}"#,
        r#"Bar: Removed from the bar | Clock | {"id":"omarchy.clock","on":true}"#,
        "Bar: Added to the bar | Gone | ",
        r#"Agentic: Disconnected | Grok | {"id":"grok","on":true}"#,
        "Agentic: Connected | Grok · undone | ",
        "Agentic: Connected | Pi | ",
        r#"Applications: Starts at login | Tray | {"id":"tray","on":false}"#,
        r#"Applications: No longer starts at login | Firefox | {"id":"firefox","on":true}"#,
        "Applications: Starts at login | Twice | ",
        r#"Hooks: Turned off | Show | {"on":true,"path":"font-set.d/20-show.sh.sample"}"#,
        "Hooks: Turned on | Show · undone | ",
        "Environment: Variable set | MODE: On | ",
    ];
    assert_eq!(said, want);
}

/// Under its name nothing says that name once more.
#[test]
fn a_name_is_not_said_twice() {
    let mut s = AppState::default();
    let app = |name: &str, about: &str| json!({"id": name, "name": name, "comment": about, "source": "", "at_login": false, "icon": ""});
    let rows = [app("Firefox", "Browse the web"), app("Zed", "zed "), app("Kitty", ""), app("Zoom", "Zoom calls")];
    s.metrics
        .put(Metric::AppsInstalled, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let said: Vec<_> = apps::apps(&s).into_iter().map(|e| e.detail).collect();
    assert_eq!(said, ["Browse the web", "", "", "Zoom calls"]);
    // The value of a variable is no description, whatever it is.
    let row = json!({"name": "EDITOR", "value": "editor", "mine": true, "secret": false});
    let vars = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap();
    s.metrics.put(Metric::EnvironmentVariables, vars);
    assert_eq!(variables(&s)[0].detail, "editor");
}

/// A service of yours starts when you do, and one of the system with the machine. That isn't "Start",
/// which is the button beside it.
#[test]
fn a_service_says_when_it_starts() {
    let row = r#"{"name": "a.service", "about": "", "state": "running", "running": true, "failed": false,
        "at_start": true, "can_enable": true}"#;
    for (user, says) in [(true, "Starts at login"), (false, "Starts at boot")] {
        let entry = super::services::service(user, serde_json::from_str(row).unwrap());
        assert!(entry.switch.is_some_and(|(what, on, _)| what == says && on), "{says}");
    }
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

    let row = |id: &str, now: &str| json!({"id": id, "name": "displays.set_mode", "now": now, "at": 1e12});
    let rows = json!([
        row("2", "Dell: 1920 × 1080 at 144 Hz → 1920 × 1080 at 60 Hz"),
        row("1", "Dell: 3840 × 2160 at 60 Hz → 1920 × 1080 at 60 Hz"),
    ]);
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let titles: Vec<_> = changes(&s).into_iter().map(|e| e.title).collect();
    assert_eq!(titles, ["Displays: Refresh rate", "Displays: Resolution"]);
}

/// Nobody turns the machine off with the "Start" of a service.
#[test]
fn a_service_says_what_starts_with_it() {
    let start = |user: bool, name: &str| {
        let row = json!({
            "name": format!("{name}.service"), "about": "", "state": "dead", "running": false, "failed": false,
            "at_start": false, "can_enable": false,
        });
        let mut entry = service(user, serde_json::from_value(row).unwrap());
        assert_eq!(entry.buttons.len(), 1, "{name}");
        entry.buttons.remove(0)
    };
    for (names, says) in [
        (&["systemd-poweroff", "systemd-reboot", "systemd-soft-reboot", "systemd-halt"][..], "shuts down or restarts"),
        (&["rescue", "emergency", "plymouth-poweroff", "getty@tty1", "sddm"][..], "may take over the screen"),
    ] {
        for name in names {
            let button = start(false, name);
            assert_eq!(button.title, Some(format!("Start the system service {name}?")));
            assert!(button.confirm.is_some_and(|asked| asked.contains(says)), "{name}");
        }
    }
    for (user, name) in [(false, "cups"), (false, "systemd-homed"), (false, "docker"), (true, "rescue")] {
        assert!(start(user, name).confirm.is_none(), "{name}");
    }
}

/// One that has done its work does what it has for the shutdown as it is stopped, so that is always asked about.
#[test]
fn a_finished_service_asks_first() {
    let of = |name: &str| {
        let row = json!({
            "name": name, "about": "", "state": "exited", "running": true, "failed": false,
            "at_start": true, "can_enable": true,
        });
        service(false, serde_json::from_value(row).unwrap())
    };
    let entry = of("ufw.service");
    let [again] = &entry.buttons[..] else { panic!("{} buttons", entry.buttons.len()) };
    let stop = entry.asides.first().unwrap();
    assert_eq!((again.label.as_str(), stop.label.as_str(), entry.value.as_str()), ("Run again", "Stop", "Finished"));
    assert_eq!(again.title.as_deref(), Some("Run the system service ufw again?"));
    assert_eq!(stop.title.as_deref(), Some("Stop the system service ufw?"));
    for button in [again, stop] {
        assert!(button.confirm.as_ref().is_some_and(|asked| asked.contains("at shutdown happens now")));
    }
    assert!(entry.switch.is_some());
    let entry = of("user-runtime-dir@1000.service");
    let asked = [entry.buttons[0].confirm.as_deref(), entry.asides.first().unwrap().confirm.as_deref()];
    assert_eq!(asked, [Some(super::overview::CLOSES_ALL); 2]);
}

/// Nobody loses the desktop to a press beside a name that says little.
#[test]
fn a_service_says_what_ends_with_it() {
    let asked = |user: bool, name: &str| {
        let row = json!({
            "name": format!("{name}.service"), "about": "", "state": "running", "running": true, "failed": false,
            "at_start": true, "can_enable": false,
        });
        let entry = service(user, serde_json::from_value(row).unwrap());
        assert_eq!(entry.buttons.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["Restart", "Stop"], "{name}");
        let about = |button: &Button| match button.confirm.as_deref() {
            None => "nothing",
            Some(asked) if asked.starts_with("The desktop closes") => "desktop",
            Some(asked) if asked.starts_with("Most programs") => "programs",
            Some(asked) if asked.starts_with("All running containers") => "containers",
            Some(_) => "service",
        };
        [0, 1].map(|i| about(&entry.buttons[i]))
    };
    for (user, name) in [
        (true, "wayland-wm@hyprland.desktop"),
        (true, "wayland-session-bindpid@14593"),
        (false, "user@1000"),
        (false, "user-runtime-dir@1000"),
        (false, "greetd"),
    ] {
        assert_eq!(asked(user, name), ["desktop"; 2], "{name}");
    }
    assert_eq!([asked(true, "dbus-broker"), asked(false, "dbus-broker")], [["programs"; 2]; 2]);
    assert_eq!(asked(false, "docker"), ["containers"; 2]);
    for (user, name) in [
        (false, "docker-registry"),
        (true, "pipewire"),
        (true, "wayland-wm-app-daemon"),
        (false, "cups"),
        (false, "lynx"),
    ] {
        assert_eq!(asked(user, name), ["nothing", "service"], "{name}");
    }
}

/// The log names a time zone as its menu does, also before the page of that menu was open.
#[test]
fn a_time_zone_goes_by_its_city() {
    let s = AppState::default();
    for (zone, city) in
        [("America/New_York", "New York"), ("America/Kentucky/Louisville", "Louisville"), ("UTC", "UTC")]
    {
        assert_eq!(super::changes::named(&s, Metric::SystemTimezone, &Value::Text(zone.into())), city);
    }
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

/// Every symbol that Omarchy types has a name, where Omarchy is installed.
#[test]
fn symbols_have_names() {
    let file = std::fs::read_to_string("/usr/share/omarchy/default/xcompose").unwrap_or_default();
    let texts: Vec<_> = file.lines().filter_map(|line| line.split_once(": \"")?.1.split('"').next()).collect();
    assert!(file.is_empty() || texts.len() > 10, "{file}");
    for text in texts {
        assert!(!super::symbol_name(text).is_empty(), "{text} has no name");
    }
    assert_eq!(super::symbol_name("ann@example.org"), "");
}

/// What starts at login says what it is for, if it does, and then the command, which can be copied.
#[test]
fn startup_apps_say_what_they_are_for() {
    let row = |id: &str, command: &str, comment: Option<&str>| json!({"id": id, "name": id, "command": command, "icon": "", "on": true, "comment": comment});
    let rows = [
        row("Tray", "tray --quiet", Some("Shows print jobs.")),
        row("Keys", "keys", Some("Remembers passwords")),
        row("Folders", "update-folders", None),
        row("Notes", "notes --hidden", Some("notes")),
        row("Sync", "sync", None),
    ];
    let mut s = AppState::default();
    s.metrics.put(Metric::AppsStartup, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all = startup(&s);
    let said: Vec<_> = all.iter().map(|e| (e.detail.as_str(), e.copied())).collect();
    let want = [
        ("Shows print jobs · tray --quiet", ("Copy command", "tray --quiet")),
        ("Remembers passwords", ("Copy details", "Remembers passwords")),
        ("update-folders", ("Copy command", "update-folders")),
        ("notes --hidden", ("Copy command", "notes --hidden")),
        ("", ("Copy details", "")),
    ];
    assert_eq!(said, want);
}

/// Of what a service says in two halves, the one that tells it from others comes first.
#[test]
fn a_service_tells_first_what_is_its_own() {
    use super::services::telling_first;
    let table = [
        ("Virtual filesystem service - disk device monitor", "Disk device monitor · Virtual filesystem service"),
        ("Virtual filesystem service", "Virtual filesystem service"),
        ("Self-contained tool", "Self-contained tool"),
        ("Unfinished - ", "Unfinished - "),
    ];
    for (about, want) in table {
        assert_eq!(telling_first(about), want);
    }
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

/// What programs say about themselves reads as if one had written it.
#[test]
fn descriptions_are_written_alike() {
    for (name, about, want) in [
        ("git", "the fast distributed version control system", "The fast distributed version control system"),
        ("Cursor", "The AI Code Editor.", "The AI Code Editor"),
        ("exfatprogs", "exFAT filesystem utilities", "exFAT filesystem utilities"),
        ("containerd", "containerd container runtime", "containerd container runtime"),
        // Those that say nothing.
        ("Mail", "mail", ""),
        ("Mail", "Mail.", ""),
        ("com.example.player", "player", ""),
        ("Mail", " ", ""),
        // A period that belongs there.
        ("a", "Edits pictures, sounds, etc.", "Edits pictures, sounds, etc."),
        ("a", "Loading...", "Loading..."),
        ("a", "Keeps notes. Finds them again.", "Keeps notes. Finds them again."),
    ] {
        assert_eq!(super::described(name, about), want, "{about}");
    }
    let mut s = AppState::default();
    let mut put = |metric: Metric, row: serde_json::Value| {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
    };
    let about = "reads the sensors of a machine.";
    let service = json!({"name": "x.service", "about": about, "state": "active", "running": true, "failed": false,
        "at_start": true, "can_enable": true});
    put(Metric::ServicesUser, service.clone());
    put(Metric::ServicesSystem, service);
    put(Metric::SoftwarePackages, json!({"name": "x", "version": "1", "about": about, "size": 1, "source": "a"}));
    put(Metric::SoftwareUpdates, json!({"name": "x", "version": "1", "available": "2", "about": about}));
    let app = json!({"id": "x", "name": "X", "icon": "", "comment": about, "command": "x", "on": true});
    put(Metric::AppsStartup, app);
    let all = [user_services(&s), system_services(&s), packages(&s), updates(&s), startup(&s)];
    for rows in all {
        assert!(rows[0].detail.starts_with("Reads the sensors of a machine"), "{}", rows[0].detail);
        assert!(!rows[0].detail.contains("machine."), "{}", rows[0].detail);
    }
}

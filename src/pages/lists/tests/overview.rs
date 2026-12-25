//! Problems and programs.

use super::super::*;
use super::machine;
use crate::metrics::{Metric, Reading, ServicesSystemRow, State};
use crate::pages::Entry;
use crate::state::AppState;
use serde_json::json;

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
    assert_eq!(told.iter().filter(|e| e.alert).count(), super::super::super::troubles(&s));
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

//! What a row tells, and what of it is heard.

use crate::{app, machine, press, reading, settle, spoken, texts};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Where a disk is and what is on it is told in whole parts, as many as there is room for. The rest
/// is told by its tooltip, and to who listens.
#[test]
fn a_disk_is_told_in_whole_parts() {
    let whole = "/run/media/user/My stick · Not encrypted · /dev/sda1 · exfat";
    let mut counts = Vec::new();
    for width in [560.0, 700.0, 1040.0] {
        let mut s = machine(Hub::Disks);
        let rows = vec![
            json!({"path": "/run/media/user/My stick", "title": "My stick", "device": "/dev/sda1", "kind": "exfat", "size": 9e11, "used": 1e11, "free": 8e11, "full": false, "encrypted": false}),
        ];
        s.metrics.put(Metric::DisksMounted, Reading { rows, ..reading(State::Ok, []) });
        let mut rt = app(s, (width, 900.0));
        let line = rt.elements().into_iter().find(|e| e.path.ends_with("My stick hint")).expect("no line");
        let words = line.text.clone().unwrap();
        assert!(whole.starts_with(&words), "{words}");
        let needs = rune::text::advance(&words, atmos::theme::type_::HINT);
        // The first part is there even if it has to be cut off.
        let fits = needs <= line.rect[2] + 0.5 || !words.contains(" · ");
        assert!(fits, "{width}: “{words}” needs {needs} of {}", line.rect[2]);
        assert!(rt.accessibility_json().to_string().contains(whole), "{width}");
        counts.push(words.split(" · ").count());
        if words != whole {
            rt.pointer_move(line.rect[0] + 5.0, line.rect[1] + 5.0);
            settle(&mut rt);
            assert!(rt.elements().iter().any(|e| e.path.contains("/tip/") && e.text.as_deref() == Some(whole)));
        }
    }
    assert!(counts[0] < 4 && counts[2] == 4, "{counts:?}");
}

/// A program that runs twice, each time with several processes, is two rows. Which is which is told by
/// their first process, on the row, to who hears its buttons, and before it is ended.
#[test]
fn a_program_that_runs_twice_is_told_apart() {
    let process = |pid: &str, name: &str, parts: u32| json!({"pid": pid, "name": name, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": parts, "app": "", "icon": ""});
    let mut s = machine(Hub::Monitor);
    let rows = [process("70", "game", 8), process("80", "game", 8), process("90", "game", 2), process("95", "bar", 8)];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 6000.0));
    let all = texts(&rt);
    for told in ["Process 70 and 7 others", "Process 80 and 7 others", "Process 90 and 1 other", "8 processes"] {
        assert_eq!(all.iter().filter(|text| *text == told).count(), 1, "{told}: {all:?}");
    }
    let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    let name = "Force quit: game, Process 80 and 7 others";
    assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{names:?}");
    press(&mut rt, "list system.processes 80 button 1");
    settle(&mut rt);
    let question = "Process 80 and 7 others are stopped at once. Unsaved work is lost.";
    assert!(texts(&rt).iter().any(|text| text.replace('\u{a0}', " ") == question), "{:?}", texts(&rt));
}

/// Which apps are on a workspace is told beside how many windows it has. Where that isn't known, only the number.
#[test]
fn a_workspace_tells_its_apps() {
    let mut rt = app(machine(Hub::Workspaces), (1040.0, 1200.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|text| text == what);
    // Games by their titles.
    assert!(says(&rt, "3 windows · Battle.net, Firefox, Star Racer"), "{:?}", texts(&rt));
    assert!(says(&rt, "3 windows · Firefox, mail.example.com, org.example.Terminal"));
    assert!(says(&rt, "No windows"));
    let on = |name: &str, windows: u32, apps: &str| json!({"name": name, "display": "eDP-1", "windows": windows, "apps": apps});
    let rows = vec![on("1", 2, ""), on("2", 1, "Firefox")];
    rt.state.metrics.put(Metric::WorkspacesOpen, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "2 windows") && says(&rt, "1 window · Firefox"));
}

/// Whoever hears a row doesn't hear what stands over its columns. "0.0%, 409 MB" could be anything.
#[test]
fn a_value_is_heard_with_the_name_of_its_column() {
    let hears = |hub: Hub, said: &str| {
        let rt = app(machine(hub), (1040.0, 4000.0));
        let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
        assert!(names.iter().any(|name| name == said), "{hub:?} doesn't say {said}: {names:?}");
        // It looks as it did.
        let (column, value) = said.split_once(": ").unwrap();
        let seen = texts(&rt);
        assert!(!seen.iter().any(|t| t == said) && seen.iter().any(|t| t == value), "{hub:?} shows {column}");
    };
    hears(Hub::Monitor, "Processor: 0.0%");
    hears(Hub::Monitor, "Memory: 409 MB");
    hears(Hub::Monitor, "Temperature: 47 °C");
    hears(Hub::Monitor, "Limit: 100 °C");
    hears(Hub::Software, "Version: 5.1");
    hears(Hub::Services, "Status: Running");
    // Without a name over it, a value is all there is to say.
    let rt = app(machine(Hub::Input), (1040.0, 4000.0));
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Touchpad"));
}

/// "Scan for networks" isn't heard as "Scan: Scan for networks". The button of an app says what it does to it all the
/// same, whatever that is called.
#[test]
fn nothing_is_heard_twice() {
    let names = |rt: &Runtime<AppState>| -> Vec<String> {
        spoken(rt).iter().filter_map(|(node, _)| Some(node["name"].as_str()?.to_string())).collect()
    };
    for &hub in Hub::ALL {
        for name in names(&app(machine(hub), (1040.0, 6000.0))) {
            let twice = name.split_once(": ").is_some_and(|(does, what)| what.starts_with(&format!("{does} ")));
            assert!(!twice, "{hub:?}: {name}");
        }
    }
    let mut s = machine(Hub::Applications);
    let office = json!({"id": "office", "name": "Open Office", "comment": "", "source": "You", "icon": "", "at_login": false, "command": ""});
    s.metrics
        .put(Metric::AppsInstalled, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [office]})).unwrap());
    assert!(names(&app(s, (1040.0, 3000.0))).contains(&"Open: Open Office".into()));
    let names = names(&app(machine(Hub::Diagnostics), (1040.0, 6000.0)));
    assert!(names.iter().any(|name| name == "2 crashes") && !names.iter().any(|name| name.starts_with("Crashes: ")));
}

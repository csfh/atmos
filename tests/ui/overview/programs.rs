//! The programs that run.

use crate::{RED, app, key, machine, press, reading, settle, texts};
use atmos::Hub;
use atmos::metrics::{Metric, Reading, State};
use rune::Key;
use serde_json::json;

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

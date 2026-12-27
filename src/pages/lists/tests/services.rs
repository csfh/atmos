//! Services and what starts with the desktop.

use super::super::*;
use crate::metrics::Metric;
use crate::pages::Button;
use crate::state::AppState;
use serde_json::json;

#[test]
fn a_service_says_what_it_does() {
    let said = ["running", "dead", "not running", "exited", "start-pre", "stop-sigterm", "auto-restart"].map(doing);
    let want = ["Running", "Not running", "Not running", "Finished", "Starting", "Stopping", "Restarting"];
    assert_eq!(said, want);
}

/// A service of yours starts when you do, and one of the system with the machine. That isn't "Start",
/// which is the button beside it.
#[test]
fn a_service_says_when_it_starts() {
    let row = r#"{"name": "a.service", "title": "a", "about": "", "state": "running", "running": true, "failed": false,
        "at_start": true, "can_enable": true}"#;
    for (user, says) in [(true, "Starts at login"), (false, "Starts at boot")] {
        let entry = super::super::services::service(user, serde_json::from_str(row).unwrap());
        assert!(entry.switch.is_some_and(|(what, on, _)| what == says && on), "{says}");
    }
}

/// What else happens as a service is started, stopped or left out, atmosd says of the few where it is more than anybody
/// would think. Then it is asked about first.
#[test]
fn a_service_asks_about_what_else_happens() {
    let asked = |running: bool, told: serde_json::Value| {
        let mut row = json!({
            "name": "a.service", "title": "a", "about": "", "state": "running", "running": running, "failed": false,
            "at_start": true, "can_enable": true,
        });
        row.as_object_mut().unwrap().extend(told.as_object().unwrap().clone());
        let entry = service(false, serde_json::from_value(row).unwrap());
        let of =
            |b: &Button| (b.label.clone(), b.title.clone().unwrap_or_default(), b.confirm.clone().unwrap_or_default());
        entry.buttons.iter().chain(&entry.asks).map(of).collect::<Vec<_>>()
    };
    let said = |label: &str, title: &str, confirm: &str| (label.to_string(), title.to_string(), confirm.to_string());
    let usual = "Anything that depends on this service stops working until it is started again.";
    let plain = [said("Restart", "", ""), said("Stop", "Stop the system service a?", usual)];
    assert_eq!(asked(true, json!({})), plain);
    let ends = [
        said("Restart", "Restart the system service a?", "All closes."),
        said("Stop", "Stop the system service a?", "All closes."),
    ];
    assert_eq!(asked(true, json!({"stopping": "All closes."})), ends);
    assert_eq!(asked(false, json!({})), [said("Start", "", "")]);
    let starts = [said("Start", "Start the system service a?", "It turns off.")];
    assert_eq!(asked(false, json!({"starting": "It turns off."})), starts);
    let later = said("Turn off", "Turn off “Starts at boot” for a?", "No desktop.");
    assert_eq!(asked(true, json!({"disabling": "No desktop."})), [&plain[..], &[later]].concat());
}

/// One that has done its work does what it has for the shutdown as it is stopped, so that is always asked about.
#[test]
fn a_finished_service_asks_first() {
    let of = |stopping: Option<&str>| {
        let row = json!({
            "name": "ufw.service", "title": "ufw", "about": "", "state": "exited", "running": true, "failed": false,
            "at_start": true, "can_enable": true, "stopping": stopping,
        });
        service(false, serde_json::from_value(row).unwrap())
    };
    let entry = of(None);
    let [again] = &entry.buttons[..] else { panic!("{} buttons", entry.buttons.len()) };
    let stop = entry.asides.first().unwrap();
    assert_eq!((again.label.as_str(), stop.label.as_str(), entry.value.as_str()), ("Run again", "Stop", "Finished"));
    assert_eq!(again.title.as_deref(), Some("Run the system service ufw again?"));
    assert_eq!(stop.title.as_deref(), Some("Stop the system service ufw?"));
    for button in [again, stop] {
        assert!(button.confirm.as_ref().is_some_and(|asked| asked.contains("at shutdown happens now")));
    }
    assert!(entry.switch.is_some());
    let entry = of(Some("All closes."));
    let asked = [entry.buttons[0].confirm.as_deref(), entry.asides.first().unwrap().confirm.as_deref()];
    assert_eq!(asked, [Some("All closes."); 2]);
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
    let said: Vec<_> = all.iter().map(|e| (&*e.detail, e.copied())).collect();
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
    use super::super::services::telling_first;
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

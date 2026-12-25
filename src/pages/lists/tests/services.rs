//! Services and what starts with the desktop.

use super::super::*;
use crate::metrics::Metric;
use crate::pages::Button;
use crate::state::AppState;
use serde_json::json;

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

/// A service of yours starts when you do, and one of the system with the machine. That isn't "Start",
/// which is the button beside it.
#[test]
fn a_service_says_when_it_starts() {
    let row = r#"{"name": "a.service", "about": "", "state": "running", "running": true, "failed": false,
        "at_start": true, "can_enable": true}"#;
    for (user, says) in [(true, "Starts at login"), (false, "Starts at boot")] {
        let entry = super::super::services::service(user, serde_json::from_str(row).unwrap());
        assert!(entry.switch.is_some_and(|(what, on, _)| what == says && on), "{says}");
    }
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
    assert_eq!(asked, [Some(super::super::overview::CLOSES_ALL); 2]);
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

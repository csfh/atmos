//! Readings that are missing, wrong or not there yet.

use rune::Runtime;
use serde_json::{Value as Json, json};

use super::{
    app, asked, machine, plain, press, problem, reading, rect_of, settle, single, spoken, texts, unread, write,
};
use atmos::metrics::{Absence, Metric, Reading, State, Value};
use atmos::{AppState, Hub};

/// Before anything was read no page may show a value.
#[test]
fn nothing_is_made_up() {
    for &hub in Hub::ALL {
        let rt = app(AppState { active_hub: hub, ..AppState::default() }, (1040.0, 3000.0));
        for e in rt.elements() {
            // It says that something is to be chosen, and not what is.
            if e.path.ends_with("/hooks.add-trigger") {
                continue;
            }
            assert!(!["switch", "slider", "combobox"].contains(&e.role), "{hub:?} has a control: {}", e.path);
        }
        assert!(!texts(&rt).iter().any(|t| t.contains("GB") || t.ends_with('%')), "{hub:?}: {:?}", texts(&rt));
    }
}

#[test]
fn readings_say_what_is_wrong_with_them() {
    let shown = |reading: Reading| {
        let mut s = AppState { active_hub: Hub::Sound, ..AppState::default() };
        s.metrics.put(Metric::AudioVolume, reading);
        texts(&app(s, (1040.0, 900.0)))
    };
    let number = |state| single(state, Value::Number(40.0));
    assert!(shown(number(State::Ok)).contains(&"40%".into()));
    let stale = shown(number(State::Stale));
    assert!(stale.contains(&"40%".into()) && stale.contains(&"Not updating: it broke.".into()), "{stale:?}");
    assert!(shown(reading(State::Unavailable, [])).contains(&"It broke".into()));
    assert!(shown(reading(State::Denied, [])).contains(&"Atmos may not read this: it broke.".into()));
}

/// A list says that it is the list that couldn't be read, and why unless the button above it tells that already.
#[test]
fn a_list_says_once_why_it_could_not_be_read() {
    let shown = |state, failed: Option<&str>| {
        let mut s = machine(Hub::Software);
        s.metrics.put(Metric::SoftwareUpdates, reading(state, []));
        if let Some(why) = failed {
            s.metrics.fail("software.check_updates", why.into());
        }
        texts(&app(s, (1040.0, 900.0)))
    };
    for (state, what) in [(State::Failed, "This list couldn't be read"), (State::Stale, "This list may be out of date")]
    {
        let (alone, told) = (format!("{what}: it broke."), format!("{what}."));
        assert!(shown(state, None).contains(&alone), "{state:?}");
        let both = shown(state, Some("it broke"));
        assert!(both.contains(&told) && both.contains(&"It broke.".into()) && !both.contains(&alone), "{both:?}");
        // Something else went wrong with the button.
        assert!(shown(state, Some("it is busy")).contains(&alone), "{state:?}");
    }
}

/// Settings missing for one reason are one line.
#[test]
fn missing_settings_are_told_once() {
    let mut s = AppState { active_hub: Hub::Power, ..AppState::default() };
    for metric in [Metric::BatteryCharge, Metric::BatteryState, Metric::BatteryTimeLeft] {
        s.metrics.put(metric, Reading { reason: Some("no battery".into()), ..reading(State::Unavailable, []) });
    }
    let rt = app(s, (1040.0, 900.0));
    let told: Vec<_> = texts(&rt).into_iter().filter(|t| t.to_lowercase().contains("no battery")).collect();
    assert_eq!(told.len(), 1, "{told:?}");

    // The title of a section says what all of it is about.
    let mut s = machine(Hub::Tweaks);
    let gone = || Reading { reason: Some("a-tool is not installed".into()), ..reading(State::Unavailable, []) };
    let memory = &atmos::pages::of(Hub::Tweaks)[0];
    memory.items.iter().flat_map(atmos::pages::Item::metrics).for_each(|metric| s.metrics.put(*metric, gone()));
    assert!(texts(&app(s, (1040.0, 900.0))).contains(&"Not available: a-tool is not installed.".into()));
}

/// A button is there while it would do something. How it went is told even once it is gone.
#[test]
fn only_what_makes_sense_is_offered() {
    let now = |state: &str, value: Json| -> Reading {
        let values = if value.is_null() { json!({}) } else { json!({"": value}) };
        serde_json::from_value(json!({"state": state, "at": 1, "reason": "no reader", "values": values})).unwrap()
    };
    let (add, remove) = ("security.set_up_fingerprint button", "security.remove_fingerprint button");
    for (reading, can_add, can_remove) in [
        (now("ok", json!("Not set up")), true, false),
        (now("ok", json!("Ready")), false, true),
        (now("unavailable", Json::Null), false, false),
        // There is no telling, so either may be what helps.
        (now("failed", Json::Null), true, true),
    ] {
        let mut s = machine(Hub::Security);
        s.metrics.put(Metric::SecurityFingerprint, reading.clone());
        let rt = app(s, (1040.0, 1400.0));
        let there = (rt.find(add).is_some(), rt.find(remove).is_some());
        assert_eq!(there, (can_add, can_remove), "{reading:?}");
    }

    // What the encryption of the drive is worth depends on whether it unlocks itself.
    let (allow, stop) = ("security.allow_passwordless_start button", "security.stop_passwordless_start button");
    for (says, can_allow, can_stop) in [("Off", true, false), ("Next 3 starts", false, true), ("Always", false, true)] {
        let mut s = machine(Hub::Security);
        s.metrics.put(Metric::SecurityPasswordlessStart, now("ok", json!(says)));
        let rt = app(s, (1040.0, 1800.0));
        assert_eq!((rt.find(allow).is_some(), rt.find(stop).is_some()), (can_allow, can_stop), "{says}");
        let protects = texts(&rt).iter().any(|t| t == "Protects your files if the drive is stolen.");
        assert_eq!(protects, can_allow, "{says}");
    }

    // Restarting what sets the clock would start it where it was turned off.
    for (says, can) in [("Synchronized", false), ("Not synchronized", true), ("Set manually", false)] {
        let mut s = machine(Hub::System);
        s.metrics.put(Metric::SystemClock, now("ok", json!(says)));
        let rt = app(s, (1040.0, 2400.0));
        assert_eq!(rt.find("system.synchronize_clock button").is_some(), can, "{says}");
        let mut s = machine(Hub::System);
        s.metrics.put(Metric::SystemClock, now("ok", json!(says)));
        let rt = app(s, (560.0, 2400.0));
        assert_eq!(rect_of(&rt, "/system.clock")[3], 56.0, "{says}");
    }

    // Without a picture there is one to choose.
    let mut s = machine(Hub::Accounts);
    s.metrics.put(Metric::AccountsPicture, now("unavailable", Json::Null));
    assert!(app(s, (1040.0, 1400.0)).find("accounts.set_picture button").is_some());

    let mut s = machine(Hub::Capture);
    assert!(app(machine(Hub::Capture), (1040.0, 1400.0)).find("capture.stop button").is_none());
    s.metrics.put(Metric::CaptureRecording, now("ok", json!(true)));
    let mut rt = app(s, (1040.0, 1400.0));
    press(&mut rt, "capture.stop button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "capture.stop", "value": {}}));
    rt.state.metrics.answer(1_000_001, Err("it goes on".into()));
    rt.state.metrics.put(Metric::CaptureRecording, now("ok", json!(false)));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("capture.stop button").is_none() && texts(&rt).contains(&"It goes on.".into()));
}

/// What has no known size says nothing about it, and not that it is empty.
#[test]
fn a_package_without_a_size_has_none() {
    let mut s = machine(Hub::Software);
    let row = |name: &str, size: f64| json!({"name": name, "version": "2.0", "about": "", "size": size, "source": ""});
    let table = json!({"state": "ok", "at": 1, "rows": [row("known", 1000.0), row("unknown", 0.0)]});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 1200.0)));
    let after = |name: &str| all.iter().skip_while(|t| *t != name).skip(1).take(3).collect::<Vec<_>>();
    assert_eq!(after("known"), ["2.0", "1.0 KB", "Remove"]);
    assert_eq!(after("unknown")[..2], ["2.0", "Remove"]);
}

/// With Wi-Fi or Bluetooth off, what needs it says so and can't be pressed. The list has nothing to add.
#[test]
fn what_needs_a_radio_waits_for_it() {
    let scans = [
        (Hub::Network, Metric::NetworkWifi, Metric::NetworkWifiNetworks, "network.wifi_scan button", "Wi-Fi"),
        (Hub::Bluetooth, Metric::BluetoothPowered, Metric::BluetoothNearby, "bluetooth.scan button", "Bluetooth"),
    ];
    for (hub, radio, table, scan, name) in scans {
        let shown = |on: bool| {
            let mut s = machine(hub);
            s.metrics.put(radio, single(State::Ok, Value::Flag(on)));
            let none = json!({"state": "ok", "at": 1, "rows": []});
            s.metrics.put(table, serde_json::from_value(none).unwrap());
            app(s, (1040.0, 2000.0))
        };
        let (off, first) = (format!("{name} is off"), format!("Turn on {name} first."));
        let ready =
            |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.path.ends_with(scan)).unwrap().focusable;

        let mut rt = shown(true);
        assert!(ready(&rt) && !texts(&rt).iter().any(|t| *t == off || *t == first), "{hub:?}");
        press(&mut rt, scan);
        assert!(asked(&mut rt).is_object());

        let mut rt = shown(false);
        assert!(!ready(&rt) && texts(&rt).contains(&first) && !texts(&rt).contains(&off), "{hub:?}");
        let list = format!("/list {}", table.name());
        let line = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.contains(&list));
        assert!(!line(&rt) && line(&shown(true)), "{hub:?}");
        // Nor what atmosd says of it then.
        let why = Reading { reason: Some(format!("{name} is off")), ..reading(State::Unavailable, []) };
        rt.state.metrics.put(table, why);
        rt.invalidate();
        settle(&mut rt);
        assert!(!line(&rt) && !texts(&rt).contains(&off), "{hub:?}");
        press(&mut rt, scan);
        assert!(rt.state.metrics.unsent.is_empty(), "{hub:?} asked for it");

        // Nor is there room for it the next time, before anything is read.
        let mut s = machine(hub);
        s.memory.remember_lists(vec![(atmos::memory::room_key(hub, &list[1..]), atmos::memory::Room::NONE)]);
        assert!(!line(&app(unread(hub, s.memory), (1040.0, 2000.0))), "{hub:?}");
    }
}

/// A time that comes after another has ended the wait says that it is of no use.
#[test]
fn a_time_that_comes_too_late_says_so() {
    let said = |dim: f64, screensaver: f64, lock: f64, suspend: f64, on: bool| {
        let mut s = machine(Hub::Idle);
        let times = [
            (Metric::IdleDim, dim),
            (Metric::IdleScreensaver, screensaver),
            (Metric::IdleLock, lock),
            (Metric::IdleSuspend, suspend),
        ];
        for (metric, v) in times {
            s.metrics.put(metric, single(State::Ok, Value::Number(v)));
        }
        s.metrics.put(Metric::IdleScreensaverEnabled, single(State::Ok, Value::Flag(on)));
        s.metrics.put(Metric::IdleStayAwake, single(State::Ok, Value::Flag(false)));
        let all = texts(&app(s, (1040.0, 1200.0)));
        all.into_iter().filter(|t| t.starts_with("Never ")).collect::<Vec<_>>()
    };
    assert!(said(60.0, 150.0, 300.0, 1800.0, true).is_empty());
    assert_eq!(said(0.0, 600.0, 300.0, 0.0, true), ["Never starts, because the screen locks first."]);
    assert_eq!(
        said(900.0, 600.0, 0.0, 300.0, true),
        ["Never dims, because the machine suspends first.", "Never starts, because the machine suspends first."]
    );
    // At the same time, or never, is no trouble, and a screensaver that is off has more to say.
    assert!(said(0.0, 300.0, 300.0, 0.0, true).is_empty());
    assert!(said(0.0, 0.0, 300.0, 60.0, true).is_empty());
    assert!(said(0.0, 600.0, 300.0, 0.0, false).is_empty());
}

/// While the machine is kept awake its screen isn't locked either, whatever time is set for that. Each of the times
/// says so, and nothing moves.
#[test]
fn stay_awake_is_told_where_it_counts() {
    const SAYS: &str = "Has no effect while Stay awake is turned on.";
    let open_in = |width: f32, awake: bool, saver: bool| {
        let mut s = machine(Hub::Idle);
        for (metric, v) in [
            (Metric::IdleDim, 60.0),
            (Metric::IdleScreensaver, 150.0),
            (Metric::IdleLock, 300.0),
            (Metric::IdleSuspend, 1800.0),
        ] {
            s.metrics.put(metric, single(State::Ok, Value::Number(v)));
        }
        s.metrics.put(Metric::IdleScreensaverEnabled, single(State::Ok, Value::Flag(saver)));
        s.metrics.put(Metric::IdleStayAwake, single(State::Ok, Value::Flag(awake)));
        app(s, (width, 1200.0))
    };
    let open = |awake, saver| open_in(1040.0, awake, saver);
    let count = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| plain(t) == SAYS).count();
    let (idle, awake) = (open(false, true), open(true, true));
    assert_eq!((count(&idle), count(&awake)), (0, 4));
    // One that is off for another reason tells that.
    assert_eq!(count(&open(true, false)), 3);
    for width in [560.0, 640.0, 700.0, 1040.0] {
        let (idle, awake) = (open_in(width, false, true), open_in(width, true, true));
        for row in ["idle.dim", "idle.lock", "idle.suspend", "idle.suspend_in_menu"] {
            assert_eq!(rect_of(&idle, row), rect_of(&awake, row), "{row} in {width}");
        }
    }
    let lock = spoken(&awake).into_iter().find(|(node, _)| node["name"] == "Lock the screen after").unwrap().0;
    assert_eq!(lock["description"], SAYS);
}

/// A machine without a touchpad has one line about it. While that isn't sure, the settings are there.
#[test]
fn a_machine_without_a_touchpad_says_so_once() {
    let said = |devices: serde_json::Value| {
        let mut s = machine(Hub::Input);
        s.metrics.put(Metric::InputDevices, serde_json::from_value(devices).unwrap());
        let rt = app(s, (1040.0, 2000.0));
        let tap = texts(&rt).iter().any(|t| t == "Tap to click");
        (tap, texts(&rt).into_iter().filter(|t| t == "No touchpad").count())
    };
    let row = |kind: &str| json!({"id": "a", "name": "A", "kind": kind});
    let listed = |kinds: &[&str]| json!({"state": "ok", "at": 1, "rows": kinds.iter().map(|kind| row(kind)).collect::<Vec<_>>()});
    assert_eq!(said(listed(&["Mouse", "Touchpad"])), (true, 0));
    assert_eq!(said(listed(&["Mouse", "Keyboard"])), (false, 1));
    assert_eq!(said(json!({"state": "failed", "at": 1, "reason": "no answer"})), (true, 0));
    let mut old = listed(&["Mouse"]);
    (old["state"], old["reason"]) = (json!("stale"), json!("no answer"));
    assert_eq!(said(old), (false, 1));
}

/// Swiping on a touchpad has a switch only where there is one, as the settings on Input. The row is as high in
/// either case, so nothing moves once that is known.
#[test]
fn there_is_no_swiping_without_a_touchpad() {
    assert!(atmos::pages::metrics(Hub::Workspaces).contains(&Metric::InputDevices), "nobody would know");
    let open = |kind: &str| {
        let mut s = machine(Hub::Workspaces);
        let rows = vec![json!({"id": "a", "name": "A", "kind": kind})];
        s.metrics.put(Metric::InputDevices, Reading { rows, ..reading(State::Ok, []) });
        app(s, (1040.0, 2000.0))
    };
    let (with, without) = (open("Touchpad"), open("Mouse"));
    let shown = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "No touchpad");
    let switch = |rt: &Runtime<AppState>| {
        let of = |e: &rune::ElementInfo| e.role == "switch" && e.path.contains("/workspaces.swipe");
        rt.elements().iter().any(of)
    };
    assert_eq!((shown(&with), switch(&with)), (false, true));
    assert_eq!((shown(&without), switch(&without)), (true, false));
    assert_eq!(rect_of(&with, "/workspaces.swipe"), rect_of(&without, "/workspaces.swipe"));
}

/// Why something isn't there is said plainly, and what needs an adapter can't be pressed without.
#[test]
fn what_is_not_there_is_said_plainly() {
    let gone = |reason: &str| Reading { reason: Some(reason.into()), ..reading(State::Unavailable, []) };
    let mut s = machine(Hub::Displays);
    s.metrics.put(Metric::DisplaysBrightness, gone("omarchy-brightness is not installed"));
    let all = texts(&app(s, (1040.0, 1200.0)));
    assert!(all.contains(&"Not available: omarchy-brightness is not installed.".into()), "{all:?}");

    let cases = [
        (Hub::Bluetooth, Metric::BluetoothPowered, "bluetooth.scan button", "Bluetooth", "the Bluetooth service"),
        (Hub::Network, Metric::NetworkWifi, "network.wifi_scan button", "Wi-Fi", "NetworkManager"),
    ];
    for (hub, radio, scan, name, service) in cases {
        let shown = |reading: Reading| {
            let mut s = machine(hub);
            s.metrics.put(radio, reading);
            let rt = app(s, (1040.0, 2000.0));
            let ready = rt.elements().into_iter().find(|e| e.path.ends_with(scan)).unwrap().focusable;
            let needs = |what: &str| texts(&rt).iter().any(|t| plain(t) == format!("Needs {what}."));
            (ready, needs(&format!("a {name} adapter")) || needs(&format!("{service} to be running")))
        };
        assert_eq!(shown(Absence::of(&format!("{name} adapter")).into()), (false, true), "{hub:?}");
        let stopped = Absence { reason: format!("{service} is not running"), lacks: Some(service.into()), mend: None };
        assert_eq!(shown(stopped.into()), (false, true), "{hub:?}");
        // That says nothing of the radio.
        assert_eq!(shown(gone("the Atmos service is not running")), (true, false), "{hub:?}");
        // It could be there.
        assert_eq!(shown(gone("a-tool is not installed")), (true, false), "{hub:?}");
    }
}

/// Where a service isn't running there is what starts it, once for all that need it, and where it isn't installed
/// there is not.
#[test]
fn a_service_that_does_not_run_can_be_started_where_it_is_missed() {
    let cases: [(Hub, &[Metric], &str, &str, &str); 4] = [
        (
            Hub::Bluetooth,
            &[Metric::BluetoothPowered],
            "bluetooth.powered",
            "the Bluetooth service",
            "bluetooth.service",
        ),
        (Hub::Network, &[Metric::NetworkWifi], "network.wifi", "NetworkManager", "NetworkManager.service"),
        (
            Hub::Power,
            &[Metric::PowerProfile],
            "power.profile",
            "the power profile service",
            "power-profiles-daemon.service",
        ),
        (
            Hub::Power,
            &[Metric::BatteryState, Metric::BatteryTimeLeft],
            "missing battery.state",
            "the battery service",
            "upower.service",
        ),
    ];
    for (hub, metrics, key, service, unit) in cases {
        for width in [480.0, 1040.0] {
            let shown = |why: &str, mend: Json| {
                let gone = json!({"state": "unavailable", "reason": format!("{service} is {why}"), "lacks": service, "mend": mend});
                let gone: Reading = serde_json::from_value(gone).unwrap();
                let mut s = machine(hub);
                for metric in metrics {
                    s.metrics.put(*metric, gone.clone());
                }
                app(s, (width, 1600.0))
            };
            let button = format!("{key} start");
            let has = |rt: &Runtime<AppState>| rt.elements().iter().filter(|e| e.path.ends_with(&button)).count();
            assert_eq!(has(&shown("not installed", Json::Null)), 0, "{unit}");

            let mut rt = shown("not running", json!({"name": "services.start", "with": {"name": unit, "user": false}}));
            assert_eq!(has(&rt), 1, "{unit}");
            press(&mut rt, &button);
            let call = asked(&mut rt).to_string();
            assert!(call.contains("services.start") && call.contains(unit) && call.contains("false"), "{call}");
            rt.state.metrics.answer(1_000_001, Err("it was not allowed".into()));
            rt.invalidate();
            settle(&mut rt);
            assert!(texts(&rt).iter().any(|t| t.contains("not allowed")), "{unit}: {:?}", texts(&rt));
        }
    }
}

/// A setting that isn't there says why, and not what it would do.
#[test]
fn a_missing_setting_leaves_out_its_hint() {
    let said = |state: State, reason: &str, values: Vec<(String, Value)>| {
        let mut s = machine(Hub::Power);
        let now = Reading { reason: Some(reason.into()), values: values.into_iter().collect(), ..reading(state, []) };
        s.metrics.put(Metric::BatteryChargeLimit, now);
        let rt = app(s, (480.0, 1200.0));
        let row = rect_of(&rt, "/battery.charge_limit");
        let hint = texts(&rt).iter().any(|t| t.starts_with("Stops charging before"));
        let why = rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| t.contains("limit charging")));
        (hint, row[3], why.map(|e| e.rect[2]))
    };
    let why = "this machine can't limit charging";
    let (hint, height, room) = said(State::Unavailable, why, Vec::new());
    let needs = rune::text::advance("This machine can't limit charging", atmos::theme::type_::VALUE);
    assert!(!hint && height < 56.0, "{height} high");
    assert!(room.is_some_and(|room| room >= needs - 0.5), "{room:?} of {needs}");
    // With a value there is something to explain.
    assert!(said(State::Ok, "", vec![(String::new(), Value::Flag(true))]).0);

    // A longer reason is told in full, in the narrowest window too.
    let cases = [
        (Hub::Input, Metric::InputAcceleration, "A curve of your own is set in ~/.config/hypr/input.lua."),
        (Hub::Displays, Metric::DisplaysBrightness, "The screen doesn't say how bright it is."),
        (Hub::Displays, Metric::DisplaysBrightness, "The screen doesn't say"),
    ];
    for (hub, metric, why) in cases {
        let mut s = machine(hub);
        // atmosd sends it without a capital and a full stop. What has a line to itself is a sentence.
        let reason = why.replacen(|c: char| c.is_uppercase(), &why[..1].to_lowercase(), 1);
        let reason = reason.trim_end_matches('.').to_string();
        s.metrics.put(metric, Reading { reason: Some(reason), ..reading(State::Unavailable, []) });
        let all = app(s, (480.0, 2000.0)).elements();
        let line = all.iter().find(|e| e.text.as_ref().is_some_and(|t| plain(t) == why)).unwrap();
        let below = line.path.ends_with(" why");
        let font = if below { atmos::theme::type_::HINT } else { atmos::theme::type_::VALUE };
        let whole = line.rect[2] >= rune::text::advance(why, font) - 0.5 || below && line.rect[3] > 30.0;
        assert!(whole && below == (why.len() > 30), "“{why}” at {:?}", line.rect);
    }
}

/// What is only in Monitor is shown there.
#[test]
fn what_cannot_be_read_can_be_shown() {
    let mut s = machine(Hub::Sentinel);
    let rows = vec![problem("cpu.usage", "the counters did not advance")];
    s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, "list diagnostics.problems cpu.usage show");
    assert_eq!(rt.state.active_hub, Hub::Monitor);
}

/// What helps with a service that failed, or a full disk, is in the menu of its problem too. Of a failing drive there
/// is nothing like it.
#[test]
fn a_failed_service_is_mended_where_it_is_told() {
    for (row, user) in [("services.system sys-bad.service", false), ("services.user usr-bad.service", true)] {
        for (does, action) in [("Log", "services.log"), ("Start", "services.start")] {
            let mut rt = app(machine(Hub::Sentinel), (1040.0, 900.0));
            press(&mut rt, &format!("list diagnostics.problems {row} › {does}"));
            let call = asked(&mut rt);
            let name = row.split_once(' ').unwrap().1;
            assert_eq!(call["key"], action);
            assert_eq!(call["value"], json!({"name": name, "user": user}), "{call}");
        }
    }
    let mut rt = app(machine(Hub::Sentinel), (1040.0, 900.0));
    assert!(rt.find("list diagnostics.problems disk sda more").is_none());
    press(&mut rt, "list diagnostics.problems disk ∕run∕media∕user∕My stick › Show disk usage");
    let call = asked(&mut rt);
    assert_eq!(
        (&call["key"], &call["value"]["path"]),
        (&json!("disks.show_usage"), &json!("/run/media/user/My stick"))
    );
    // The menu begins with what stands in the row.
    press(&mut rt, "list diagnostics.problems services.user usr-bad.service more");
    let items = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/") && e.role == "menuitem");
    let items: Vec<_> = items.filter_map(|e| e.label).collect();
    assert_eq!(items[..4], ["Ignore", "Show", "Log", "Start"]);
}

/// Night light has a color temperature only while it is on. Its row says so as others do that wait for
/// a switch, and is as high in all cases, or the page would move as the light is switched.
#[test]
fn the_color_temperature_waits_for_night_light() {
    for size in [(1040.0, 1200.0), (560.0, 1200.0)] {
        let row = |on: bool, temperature: Reading| {
            let mut s = machine(Hub::Displays);
            s.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(on)));
            s.metrics.put(Metric::DisplaysNightLightTemperature, temperature);
            let rt = app(s, size);
            let first = "Turn on Night light to change this.";
            (rect_of(&rt, "/displays.night_light_temperature"), texts(&rt).iter().any(|t| plain(t) == first))
        };
        let gone = || Reading { reason: Some("night light is off".into()), ..reading(State::Unavailable, []) };
        let (off, first) = row(false, gone());
        assert!(first);
        // Just switched on, and once its temperature is known.
        assert_eq!(row(true, gone()), (off, false), "{size:?}");
        assert_eq!(row(true, single(State::Ok, Value::Number(4000.0))), (off, false), "{size:?}");
    }
}

/// The drive that says 4000GB in its name isn't one of 3.6 TB, and modules of 16 GB aren't of 17.2.
#[test]
fn drives_and_memory_have_the_size_on_their_label() {
    let mut s = machine(Hub::Disks);
    let drive = json!({"device": "nvme0n1", "model": "Fast 4000GB", "size": 4_000_787_030_016u64, "kind": "NVMe SSD", "health": "Good", "alert": false, "holds": []});
    let full = json!({"path": "/", "title": "System", "device": "/dev/nvme0n1p1", "kind": "ext4", "size": 4_000_000_000_000u64, "used": 0, "free": 1_500_000_000_000u64, "full": false});
    let module = json!({"slot": "A1", "size": 17_179_869_184u64, "kind": "DDR5", "speed": "", "maker": ""});
    for (metric, row) in [(Metric::DisksDrives, drive), (Metric::DisksMounted, full), (Metric::HardwareMemory, module)]
    {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
    }
    let mut rt = app(s, (1040.0, 3000.0));
    let shown = |rt: &Runtime<AppState>, words: &str| texts(rt).iter().any(|text| plain(text).contains(words));
    assert!(shown(&rt, "NVMe SSD · 4 TB"), "{:?}", texts(&rt));
    assert!(shown(&rt, "1.5 TB of 4 TB free"), "{:?}", texts(&rt));
    rt.state.open(Hub::Hardware);
    rt.invalidate();
    settle(&mut rt);
    assert!(shown(&rt, "16 GB"), "{:?}", texts(&rt));
}

/// The text of the screensaver and what can be done with it are one row, which is as high with every reading. Only
/// one's own text can be replaced by the logo.
#[test]
fn the_screensaver_text_is_edited_in_its_row() {
    let open = |reading: Reading, width: f32| {
        let mut s = machine(Hub::Idle);
        s.metrics.put(Metric::IdleScreensaverText, reading);
        app(s, (width, 1600.0))
    };
    let of_words = |words: &str| single(State::Ok, Value::Text(words.into()));
    let row = "/idle.screensaver_text";
    for width in [560.0, 1040.0] {
        let pending = open(Reading::default(), width);
        for (words, buttons) in [("Omarchy logo", &["Edit"][..]), ("Custom", &["Edit", "Restore"])] {
            let rt = open(of_words(words), width);
            assert_eq!(rect_of(&rt, row), rect_of(&pending, row), "{words} {width}");
            let of_row = |e: &rune::ElementInfo| e.path.contains(&format!("{row}/")) && e.role == "button";
            let mut found: Vec<_> = rt.elements().into_iter().filter(of_row).map(|e| (e.rect[0], e.path)).collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(found.len(), buttons.len(), "{words} {width}: {found:?}");
            assert!(texts(&rt).iter().any(|t| plain(t) == "Opens in your editor."));
            for button in buttons {
                assert!(texts(&rt).iter().any(|t| t == button), "{button} for {words}");
            }
        }
    }
    let mut rt = open(of_words("Custom"), 1040.0);
    rt.state.metrics.unsent.clear();
    let edit = rt.elements().into_iter().find(|e| e.path.contains(row) && e.role == "button").unwrap();
    let [x, y, w, h] = edit.rect;
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "idle.edit_screensaver");
    // Whoever looks for the button is led to its row.
    for words in ["edit screensaver", "ascii art"] {
        let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
        press(&mut rt, "search");
        write(&mut rt, words);
        assert!(rt.find("found-idle-idle.screensaver_text").is_some(), "{words}: {:?}", texts(&rt));
    }
}

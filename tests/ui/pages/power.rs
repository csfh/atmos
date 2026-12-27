//! Power, hibernation and restarts.

use crate::{app, asked, machine, plain, press, reading, rect_of, settle, single, spoken, texts};
use atmos::metrics::{Absence, Metric, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Where it says that a restart is needed it can be done, but not by a slip of the hand.
#[test]
fn a_needed_restart_is_one_press_and_an_answer_away() {
    let mut s = machine(Hub::System);
    let mut rt = app(s, (1040.0, 2000.0));
    let has = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/power.restart button"));
    assert!(has(&rt));
    press(&mut rt, "power.restart button");
    settle(&mut rt);
    match &rt.state.overlay {
        Some(Overlay::Dialog(dialog)) => {
            assert_eq!((dialog.title.as_str(), dialog.button.as_str()), ("Restart the machine?", "Restart"));
            assert!(dialog.danger && dialog.body.contains("saved"), "{}", dialog.body);
        }
        other => panic!("{other:?}"),
    }
    assert!(rt.state.metrics.work("power.restart").is_none(), "it asks first");

    s = machine(Hub::System);
    s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text("No".into())));
    assert!(!has(&app(s, (1040.0, 2000.0))));
}

/// What ends or pauses the work on the machine says first what becomes of the open programs.
#[test]
fn the_power_buttons_say_what_becomes_of_programs() {
    let rt = app(machine(Hub::Power), (1040.0, 1200.0));
    let all = spoken(&rt);
    for (name, closes) in
        [("Lock", false), ("Suspend", false), ("Log out", true), ("Restart", true), ("Shut down", true)]
    {
        let (node, _) = all.iter().find(|(n, _)| n["role"] == "button" && n["name"] == name).unwrap();
        let hint = node["description"].as_str().unwrap_or_default();
        assert!(hint.contains("our programs") && hint.contains("Closes") == closes, "{name}: {hint}");
        assert!(texts(&rt).iter().any(|t| t == hint), "{hint}");
    }
}

/// Whatever a restart is needed for, it is told in short, with a button to do it. The rest of the row is as it was.
#[test]
fn a_needed_restart_has_a_button() {
    for width in [480.0, 1040.0] {
        let open = |why: &str| {
            let mut s = machine(Hub::System);
            s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text(why.into())));
            app(s, (width, 2000.0))
        };
        let button = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/power.restart button"));
        assert!(!button(&open("No")));
        for (why, said) in [
            ("Yes, the kernel was updated", "Kernel updated"),
            ("Yes, Hyprland was updated", "Hyprland updated"),
            ("Yes, Omarchy asks for it", "Yes"),
        ] {
            let rt = open(why);
            assert!(button(&rt), "{why}");
            let all = rt.elements();
            let told = all.iter().find(|e| e.text.as_deref() == Some(said)).expect(said);
            let needs = rune::text::advance(said, atmos::theme::type_::VALUE);
            assert!(told.rect[2] >= needs - 0.5, "{said} is cut off at {width}");
        }
    }
}

/// With a battery there are two power profiles, and Omarchy changes from one to the other. Until the battery is
/// read, it is as it was the last time.
#[test]
fn a_laptop_remembers_two_power_profiles() {
    let said = |state: State, missing: bool| {
        let mut s = machine(Hub::Power);
        let known = single(state, Value::Number(80.0));
        s.metrics.put(Metric::BatteryCharge, known);
        s.memory.missing.clear();
        if missing {
            s.memory.missing.insert(Metric::BatteryCharge.name().into(), Absence::of("battery"));
        }
        let texts = texts(&app(s, (1040.0, 2000.0)));
        let says = |words: &str| texts.iter().any(|t| plain(t) == words);
        let two = says("Remembered separately for battery and wall power.");
        assert_ne!(two, says("Balances speed and power use."), "{texts:?}");
        two
    };
    assert!(said(State::Ok, false) && said(State::Stale, false));
    assert!(!said(State::Unavailable, false) && !said(State::Pending, true));
}

/// What a machine can't do is told in the row of its button, which can't be pressed then.
#[test]
fn a_machine_that_cannot_hibernate_says_why() {
    let mut s = machine(Hub::Power);
    for metric in [Metric::PowerHibernation, Metric::PowerFirmwareSettings] {
        s.metrics.put(metric, single(State::Ok, Value::Text("Available".into())));
    }
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "power.hibernate button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "power.hibernate", "value": {}}));
    rt.state.metrics.answer(1_000_001, Ok(Default::default()));
    // That one closes everything, and asks first.
    press(&mut rt, "power.firmware button");
    assert!(rt.state.metrics.unsent.is_empty() && matches!(rt.state.overlay, Some(Overlay::Dialog(_))));

    for (reason, says) in [
        ("the kernel doesn't allow hibernation", "The kernel doesn't allow hibernation."),
        ("this machine can't sleep", "This machine can't sleep."),
        ("Omarchy has turned sleep off on this machine", "Omarchy has turned sleep off on this machine."),
    ] {
        let mut s = machine(Hub::Power);
        let none = |reason: &str| Reading { reason: Some(reason.into()), ..reading(State::Unavailable, []) };
        s.metrics.put(Metric::PowerHibernation, none(reason));
        let sleeps = reason.ends_with("hibernation");
        if !sleeps {
            s.metrics.put(Metric::IdleSuspend, none(reason));
        }
        s.metrics.put(Metric::PowerFirmwareSettings, none("no UEFI firmware"));
        let mut rt = app(s, (1040.0, 1200.0));
        let texts: Vec<_> = texts(&rt).iter().map(|text| plain(text)).collect();
        for says in [says, "Needs a machine with UEFI firmware."] {
            assert!(texts.iter().any(|text| text == says), "{says}: {texts:?}");
        }
        let told = texts.iter().filter(|text| *text == says).count();
        assert_eq!(told, if sleeps { 1 } else { 2 }, "Suspend says it too, unless only hibernating needs more");
        let suspend = (!sleeps).then_some("power.suspend button");
        for button in ["power.hibernate button", "power.firmware button"].into_iter().chain(suspend) {
            if let Some((x, y)) = rt.find(button) {
                rt.pointer_move(x, y);
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                settle(&mut rt);
            }
        }
        assert!(rt.state.metrics.unsent.is_empty() && rt.state.overlay.is_none());
    }

    // Where it only has to be set up, that is what its button does.
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Power);
        let high = rect_of(&app(machine(Hub::Power), (width, 1200.0)), "/power.shut_down")[1];
        let none = json!({
            "state": "unavailable", "reason": "hibernation is not set up", "lacks": "hibernation",
            "mend": {"name": "power.set_up_hibernation"},
        });
        s.metrics.put(Metric::PowerHibernation, serde_json::from_value(none).unwrap());
        let mut rt = app(s, (width, 1200.0));
        assert!(texts(&rt).contains(&"Set up".into()));
        assert_eq!(rect_of(&rt, "/power.shut_down")[1], high, "what is below it moved at {width}");
        press(&mut rt, "power.hibernate button");
        assert_eq!(asked(&mut rt)["key"], "power.set_up_hibernation");
    }
}

/// Hibernation takes as much of the drive as there is memory, which nobody would look for on another page. Where it
/// takes none, there is nothing to remove.
#[test]
fn the_space_of_hibernation_can_be_had_back() {
    for (takes, button) in [("134 GB", true), ("Not in use", true), ("None", false)] {
        let mut s = machine(Hub::Power);
        s.metrics.put(Metric::PowerHibernationSpace, single(State::Ok, Value::Text(takes.into())));
        let mut rt = app(s, (560.0, 1400.0));
        assert!(texts(&rt).contains(&takes.into()), "{takes}: {:?}", texts(&rt));
        assert_eq!(rt.find("power.remove_hibernation button").is_some(), button, "{takes}");
        if button {
            press(&mut rt, "power.remove_hibernation button");
            assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&mut rt)["key"], "power.remove_hibernation");
        }
    }
}

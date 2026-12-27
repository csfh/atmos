//! Power, hibernation and restarts.

use crate::{
    Atmosd, Reading, State, app, asked, machine, plain, press, reading, rect_of, settle, single, spoken, texts, value,
    without,
};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Where it says that a restart is needed it can be done, but not by a slip of the hand.
#[test]
fn a_needed_restart_is_one_press_and_an_answer_away() {
    let mut s = machine(Hub::System);
    let mut rt = app(s, (1040.0, 2000.0));
    let has =
        |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/system.restart_needed button 0"));
    assert!(has(&rt));
    press(&mut rt, "system.restart_needed button 0");
    settle(&mut rt);
    match &rt.state.overlay {
        Some(Overlay::Dialog(dialog)) => {
            assert_eq!((dialog.asks.title.as_str(), dialog.asks.button.as_str()), ("Restart the machine?", "Restart"));
            assert!(dialog.asks.danger && dialog.asks.body.contains("saved"), "{}", dialog.asks.body);
        }
        other => panic!("{other:?}"),
    }
    assert!(rt.state.feed.work("power.restart").is_none(), "it asks first");

    s = machine(Hub::System);
    s.feed.put("system.restart_needed", value("No"));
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

/// Whatever a restart is needed for, there is room to tell it, with a button to do it.
#[test]
fn a_needed_restart_has_a_button() {
    for width in [480.0, 1040.0] {
        let open = |why: &str| {
            let mut s = machine(Hub::System);
            s.feed.put("system.restart_needed", value(why));
            app(s, (width, 2000.0))
        };
        let button =
            |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/system.restart_needed button 0"));
        assert!(!button(&open("No")));
        for said in ["Kernel updated", "Hyprland updated", "Omarchy asks for it"] {
            let rt = open(said);
            assert!(button(&rt), "{said}");
            let all = rt.elements();
            let told = all.iter().find(|e| e.text.as_deref() == Some(said)).expect(said);
            let needs = rune::text::advance(said, atmos::theme::type_::VALUE);
            assert!(told.rect[2] >= needs - 0.5, "{said} is cut off at {width}");
        }
    }
}

/// With a battery there are two power profiles, and Omarchy changes from one to the other.
#[test]
fn a_laptop_has_two_power_profiles() {
    let said = |battery: Reading| {
        let mut s = machine(Hub::Power);
        s.feed.put("battery.charge", battery);
        let said = texts(&app(s, (1040.0, 2000.0)));
        let told = |words: &str| said.iter().any(|t| plain(t) == words);
        let two = told("Remembered separately for battery and wall power.");
        assert_ne!(two, told("Balances speed and power use."), "{said:?}");
        two
    };
    assert!(said(value(80.0)) && said(single(State::Stale, 80.0)) && !said(without("battery")));
}

/// What a machine can't do is told in the row of its button, which can't be pressed then.
#[test]
fn a_machine_that_cannot_hibernate_says_why() {
    let mut s = machine(Hub::Power);
    for metric in ["power.hibernation", "power.firmware_settings"] {
        s.feed.put(metric, value("Available"));
    }
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "power.hibernate button");
    assert_eq!(asked(&rt), json!({"op": "actions.run", "key": "power.hibernate"}));
    rt.state.feed.answer(1_000_001, Ok(Default::default()));
    // That one closes everything, and asks first.
    press(&mut rt, "power.firmware button");
    assert!(rt.state.feed.requests().is_empty() && matches!(rt.state.overlay, Some(Overlay::Dialog(_))));

    for (reason, told) in [
        ("the kernel doesn't allow hibernation", "The kernel doesn't allow hibernation."),
        ("this machine can't sleep", "This machine can't sleep."),
        ("Omarchy has turned sleep off on this machine", "Omarchy has turned sleep off on this machine."),
    ] {
        let mut s = machine(Hub::Power);
        let none = |reason: &str| Reading { reason: Some(reason.into()), ..reading(State::Unavailable, []) };
        s.feed.put("power.hibernation", none(reason));
        let sleeps = reason.ends_with("hibernation");
        if !sleeps {
            s.feed.put("idle.suspend", none(reason));
        }
        s.feed.put("power.firmware_settings", none("no UEFI firmware"));
        let mut rt = app(s, (1040.0, 1200.0));
        let said: Vec<_> = texts(&rt).iter().map(|text| plain(text)).collect();
        for line in [told, "Needs a machine with UEFI firmware."] {
            assert!(said.iter().any(|text| text == line), "{line}: {said:?}");
        }
        let count = said.iter().filter(|text| *text == told).count();
        assert_eq!(count, if sleeps { 1 } else { 2 }, "Suspend says it too, unless only hibernating needs more");
        let suspend = (!sleeps).then_some("power.suspend button");
        for button in ["power.hibernate button", "power.firmware button"].into_iter().chain(suspend) {
            press(&mut rt, button);
        }
        assert!(rt.state.feed.requests().is_empty() && rt.state.overlay.is_none());
    }

    // Where it only has to be set up, that is what its button does.
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Power);
        let high = rect_of(&app(machine(Hub::Power), (width, 1200.0)), "/power.shut_down")[1];
        let none = json!({
            "state": "unavailable", "reason": "hibernation is not set up", "lacks": "hibernation",
            "mend": {"name": "power.set_up_hibernation"},
        });
        s.feed.put("power.hibernation", serde_json::from_value(none).unwrap());
        let mut rt = app(s, (width, 1200.0));
        assert!(texts(&rt).contains(&"Set up".into()));
        assert_eq!(rect_of(&rt, "/power.shut_down")[1], high, "what is below it moved at {width}");
        press(&mut rt, "power.hibernate button");
        assert_eq!(asked(&rt)["key"], "power.set_up_hibernation");
    }
}

/// Hibernation takes as much of the drive as there is memory, which nobody would look for on another page. Where it
/// takes none, there is nothing to remove.
#[test]
fn the_space_of_hibernation_can_be_had_back() {
    for (takes, button) in [("134 GB", true), ("Not in use", true), ("None", false)] {
        let mut s = machine(Hub::Power);
        s.feed.put("power.hibernation_space", value(takes));
        let mut rt = app(s, (560.0, 1400.0));
        assert!(texts(&rt).contains(&takes.into()), "{takes}: {:?}", texts(&rt));
        assert_eq!(rt.find("power.hibernation_space button 0").is_some(), button, "{takes}");
        if button {
            press(&mut rt, "power.hibernation_space button 0");
            assert!(rt.state.feed.requests().is_empty(), "it asks first");
            press(&mut rt, "dialog-accept");
            assert_eq!(asked(&rt)["key"], "power.remove_hibernation");
        }
    }
}

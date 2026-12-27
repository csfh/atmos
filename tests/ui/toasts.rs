//! Notifications.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{
    SMALL, announced, app, key, long_reason, machine, on_trial, plain, press, reading, rect_of, settle, spoken,
    text_size, texts,
};
use atmos::metrics::{Metric, Reading, State};
use atmos::state::Toast;
use atmos::{AppState, Hub};

/// What finishes on its page is told there. What finishes after its page was left is told in a
/// toast, which leaves by itself unless it is about a failure or somebody is at it.
#[test]
fn what_was_left_under_way_is_told_in_a_toast() {
    const SPEED: u32 = 1_000_001;
    let start = |leave: bool| {
        let mut rt = app(machine(Hub::Network), (1040.0, 2600.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, "network.speed_test button");
        if leave {
            press(&mut rt, "nav-sound");
        }
        rt
    };
    let answer = |rt: &mut Runtime<AppState>, answer: Result<&str, &str>| {
        rt.state.metrics.answer(SPEED, answer.map(Into::into).map_err(String::from));
        rt.invalidate();
        settle(rt);
    };
    let wait = |rt: &mut Runtime<AppState>, seconds: usize| (0..seconds * 60).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let told = |rt: &Runtime<AppState>| texts(rt).contains(&"512 Mbit/s down, 40 Mbit/s up".to_string());
    let good = Ok("512 Mbit/s down, 40 Mbit/s up");

    let mut rt = start(false);
    answer(&mut rt, good);
    assert!(told(&rt) && rt.state.toasts.all.is_empty(), "its row tells it");

    let mut rt = start(true);
    answer(&mut rt, good);
    assert!(told(&rt) && texts(&rt).contains(&"Speed test".into()));
    wait(&mut rt, 9);
    assert!(!told(&rt), "it stays");

    // It stays under the pointer, and a while longer.
    let mut rt = start(true);
    answer(&mut rt, good);
    let (x, y) = rt.find("toasts").unwrap();
    rt.pointer_move(x, y);
    wait(&mut rt, 12);
    assert!(told(&rt), "it left while it was read");
    rt.pointer_move(5.0, 5.0);
    wait(&mut rt, 3);
    assert!(told(&rt), "it left right after the pointer");
    wait(&mut rt, 2);
    assert!(!told(&rt));

    // So it does with the keyboard on one of its buttons, which is lost with it.
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
    };
    let on_it = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.contains("/toast-"));
    for by_pointer in [true, false] {
        let mut rt = start(true);
        answer(&mut rt, good);
        (0..80).for_each(|_| {
            if !on_it(&rt) {
                tab(&mut rt)
            }
        });
        assert!(on_it(&rt), "the keyboard doesn't get to it");
        wait(&mut rt, 15);
        assert!(told(&rt) && on_it(&rt), "it left with the keyboard on it");
        if by_pointer {
            rt.pointer_move(300.0, 300.0);
        } else {
            (0..2).for_each(|_| {
                if on_it(&rt) {
                    tab(&mut rt)
                }
            });
            assert!(!on_it(&rt));
        }
        wait(&mut rt, 3);
        assert!(told(&rt), "it left right after");
        wait(&mut rt, 2);
        assert!(!told(&rt));
    }

    // And until whoever is in another window is back.
    let mut rt = start(true);
    rt.window_focus(true);
    rt.window_focus(false);
    answer(&mut rt, good);
    wait(&mut rt, 30);
    assert!(told(&rt), "nobody saw it");
    rt.window_focus(true);
    wait(&mut rt, 3);
    assert!(told(&rt), "it left as they came back");
    wait(&mut rt, 2);
    assert!(!told(&rt));

    // A failure stays until it is closed, and leads to where it happened.
    for close in [true, false] {
        let mut rt = start(true);
        answer(&mut rt, Err("no connection"));
        wait(&mut rt, 20);
        assert_eq!(rt.state.toasts.all.len(), 1);
        press(&mut rt, if close { "toast-close" } else { "toast-show" });
        assert!(rt.state.toasts.all.is_empty());
        assert_eq!(rt.state.active_hub, if close { Hub::Sound } else { Hub::Network });
        assert_eq!(texts(&rt).contains(&"No connection.".into()), !close, "its page tells it once more");
    }

    // Somebody who came back in time reads it on the page.
    let mut rt = start(true);
    press(&mut rt, "nav-network");
    answer(&mut rt, good);
    assert!(told(&rt) && rt.state.toasts.all.is_empty());
}

/// A toast about something in a list leads to its row, however far down that is, and also when the button
/// that was pressed is gone since.
#[test]
fn a_toast_leads_to_its_row() {
    let row = |i: usize, state: &str| {
        let (running, failed) = (state == "running", state == "failed");
        json!({"name": format!("unit{i:03}.service"), "about": "", "state": state, "running": running,
            "failed": failed, "at_start": true, "can_enable": true})
    };
    let table = |state: &str| -> Reading {
        let rows: Vec<_> = (0..150).map(|i| row(i, if i == 97 { state } else { "running" })).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    for now in ["running", "failed"] {
        let mut s = machine(Hub::Services);
        s.metrics.put(Metric::ServicesUser, table("running"));
        let mut rt = app(s, (1040.0, 800.0));
        rt.poll = Some(atmos::live::poll);
        let restart = atmos::metrics::Call::new(atmos::metrics::Action::ServicesRestart);
        rt.state.run(&restart.with("name", "unit097.service").with("user", true));
        rt.state.open(Hub::Sound);
        rt.state.metrics.answer(1_000_001, Err("a did not start: its program ended with an error".into()));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "toast-show");
        assert_eq!(rt.state.active_hub, Hub::Services);
        assert_eq!(rt.state.arrival.sought, None, "it isn't read yet");
        rt.state.metrics.put(Metric::ServicesUser, table(now));
        rt.state.metrics.put(Metric::ServicesSystem, table("running"));
        settle(&mut rt);
        assert_eq!(rt.state.arrival.sought.as_deref(), Some("list services.user unit097.service"));
        let [_, y, _, h] = rect_of(&rt, "/list services.user unit097.service");
        assert!(y > 50.0 && y + h < 770.0, "{now}: it is out of sight at {y}");
        // It says why once more, and the system's of the same name doesn't.
        let said = texts(&rt).iter().filter(|t| *t == "A did not start: its program ended with an error.").count();
        assert_eq!(said, 1, "{now}");
        // Tab goes on from there.
        key(&mut rt, Key::Tab);
        let at = rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default();
        assert!(at.contains("unit097"), "{now}: the keyboard is at {at}");
    }
}

/// What a toast says has all of the width below its title, which ends before the buttons beside it. Where it
/// is cut off, resting on it tells the whole.
#[test]
fn a_toast_uses_all_of_its_width() {
    for (width, size) in [(1040.0, 12.0), (560.0, 12.0), (560.0, 16.0)] {
        let mut s = machine(Hub::Home);
        text_size(&mut s, size);
        let toast = |key: &str, hub, text: String| Toast { key: key.into(), hub, text, failed: true, until: None };
        s.toasts.all = vec![
            toast("network.dns", Hub::Network, long_reason()),
            toast("input.touchpad_natural_scroll", Hub::Input, "Omarchy was busy with another theme".into()),
        ];
        let mut rt = app(s, (width, 720.0));
        for key in ["network.dns", "input.touchpad_natural_scroll"] {
            let of = |end: &str| rect_of(&rt, &format!("/toast {key}{end}"));
            let (card, about, words, buttons) =
                (of(""), of("/labels/about"), of(&format!("/labels/toast {key} text")), of("/buttons"));
            let case = format!("{key}, {width}, {size}: {card:?} {about:?} {words:?} {buttons:?}");
            assert!(about[0] + about[2] <= buttons[0], "{case}");
            assert!(words[1] >= buttons[1] + buttons[3] - 2.0, "{case}");
            assert!((words[0] + words[2] - buttons[0] - buttons[2]).abs() < 5.0 * size as f32 / 12.0, "{case}");
        }
        let short = rect_of(&rt, "/toast input.touchpad_natural_scroll text");
        assert!(short[3] < 17.0 * size as f32 / 12.0, "it wraps: {short:?}");
        let [x, y, w, h] = rect_of(&rt, "/toast network.dns text");
        rt.pointer_move(x + w / 2.0, y + h / 2.0);
        settle(&mut rt);
        let whole = plain(&long_reason());
        let told = rt.elements().into_iter().filter(|e| e.path.contains("tip")).filter_map(|e| e.text);
        let told: Vec<_> = told.map(|t| plain(&t)).collect();
        assert!(told.iter().any(|t| t.contains(&whole[whole.len() - 30..])), "{width}, {size}: {told:?}");
    }
}

/// As many toasts as there can be, each with a reason that goes on and on, fit in a small window.
/// Pointing at one tells the rest of it.
#[test]
fn long_toasts_leave_room_for_each_other() {
    let reason =
        format!("couldn't write /home/user/{}report.txt: no space left on device", "a-long-folder/".repeat(12));
    let mut s = machine(Hub::Home);
    let toast = |key: &str, hub| Toast { key: key.into(), hub, text: reason.clone(), failed: true, until: None };
    s.toasts.all = vec![
        toast("diagnostics.save", Hub::Diagnostics),
        toast("network.speed_test", Hub::Network),
        toast("software.add", Hub::Software),
    ];
    let mut rt = app(s, (560.0, 420.0));
    let [_, y, _, h] = rt.elements().into_iter().find(|e| e.path.ends_with("/toasts")).unwrap().rect;
    assert!(y >= 0.0 && y + h <= 420.0, "from {y}, {h} high");
    let on = rt.elements().into_iter().find(|e| e.path.ends_with("/toast software.add text")).unwrap().rect;
    rt.pointer_move(on[0] + 5.0, on[1] + 5.0);
    settle(&mut rt);
    let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text).unwrap();
    assert!(tip.starts_with("Couldn't write") && tip.ends_with("left on device."), "{tip}");
}

/// Toasts stay on the page in a small window, too: beside the sidebar, and below the title bar,
/// however little the bar about a change leaves them.
#[test]
fn toasts_stay_on_the_page_in_a_small_window() {
    for window in SMALL {
        for (searching, trial) in [(false, false), (true, false), (false, true)] {
            let mut s = machine(Hub::Home);
            text_size(&mut s, 20.0);
            if searching {
                s.open_search();
            }
            if trial {
                on_trial(&mut s);
            }
            let toast = |key: &str, hub| Toast { key: key.into(), hub, text: long_reason(), failed: true, until: None };
            s.toasts.all = vec![
                toast("diagnostics.save", Hub::Diagnostics),
                toast("network.speed_test", Hub::Network),
                toast("software.add", Hub::Software),
            ];
            let mut rt = app(s, window);
            settle(&mut rt);
            let (page, toasts, last) =
                (rect_of(&rt, "/page-area"), rect_of(&rt, "/toasts"), rect_of(&rt, "/toast software.add"));
            let case = format!("{window:?}, searching {searching}, trial {trial}: {toasts:?} on {page:?}");
            for part in [toasts, last] {
                assert!(part[0] >= page[0] && part[0] + part[2] <= page[0] + page[2] + 0.5, "{case}");
                assert!(part[1] >= page[1] - 0.5 && part[1] + part[3] <= page[1] + page[3] + 0.5, "{case}");
            }
            // The latest can be closed.
            let close = rt.elements().into_iter().rfind(|e| e.path.ends_with("/toast-close")).unwrap().rect;
            let press_close = |rt: &mut Runtime<AppState>| {
                rt.pointer_down(close[0] + 5.0, close[1] + 5.0);
                rt.frame(1.0 / 60.0);
                rt.pointer_up(close[0] + 5.0, close[1] + 5.0);
                settle(rt);
            };
            // A search that is open over the page is closed first.
            if rt.elements().iter().any(|e| e.path.ends_with("/search-scrim")) {
                press_close(&mut rt);
                assert!(searching && !rt.state.search.open && rt.state.toasts.all.len() == 3, "{case}");
            }
            press_close(&mut rt);
            assert_eq!(rt.state.toasts.all.len(), 2, "{case}");
        }
    }
}

/// Each part of an announcement with a name is announced by itself, so one is a single part.
#[test]
fn an_announcement_is_told_once() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2600.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "network.speed_test button");
    press(&mut rt, "nav-sound");
    rt.state.metrics.answer(1_000_001, Err("no connection".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), ["Speed test: No connection."]);
    let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    for button in ["Show: Speed test", "Close: Speed test"] {
        assert!(names.iter().any(|name| name == button), "{button}");
    }

    let mut rt = app(machine(Hub::Sound), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.lose(Some("run `just build` and see"));
    rt.invalidate();
    (0..240).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let told = announced(&rt);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("Not connected to the Atmos service. Run just build and see. Until"));
    press(&mut rt, "try-again");
    assert!(texts(&rt).contains(&"Trying…".into()));
    assert_eq!(announced(&rt), told, "it is told again as its button changes");
}

/// What looks the same afterwards says in its row that it was done. Once the row is gone, no toast says so.
#[test]
fn a_button_that_changes_nothing_in_sight_says_that_it_did() {
    use atmos::metrics::{Action, Call};
    let mut rt = app(machine(Hub::Services), (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.run(&Call::new(Action::ServicesRestart).with("name", "usr-ok.service").with("user", true));
    rt.state.metrics.answer(1_000_001, Ok("The service restarted.".into()));
    rt.invalidate();
    settle(&mut rt);
    let told =
        rt.elements().into_iter().find(|e| e.text.as_deref() == Some("The service restarted.")).expect("it is silent");
    assert!(told.path.contains("list services.user usr-ok.service"), "{}", told.path);
    assert!(rt.state.toasts.all.is_empty());

    let mut rt = app(machine(Hub::Sentinel), (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    let said = "The program was asked to close.";
    rt.state.run(&Call::new(Action::SystemEndProcess).with("pid", "77"));
    rt.state.metrics.answer(1_000_001, Ok(said.into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).contains(&said.into()));
    rt.state.metrics.put(Metric::SystemProcesses, reading(State::Ok, []));
    rt.invalidate();
    settle(&mut rt);
    assert!(!texts(&rt).contains(&said.into()) && rt.state.toasts.all.is_empty());
}

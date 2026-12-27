//! The service behind the pages: its menu, and what is told when it is gone.

use rune::{Key, Runtime};
use serde_json::{Value as Json, json};

use super::{
    SMALL, app, asked, key, long_reason, machine, placeholders, press, reading, rect_of, settle, single, text_size,
    texts,
};
use atmos::metrics::{Metric, State, Value, Work};
use atmos::{AppState, Hub};

fn role(rt: &Runtime<AppState>, key: &str) -> String {
    rt.elements().iter().find(|e| e.path.ends_with(key)).unwrap_or_else(|| panic!("no {key}")).role.to_string()
}

/// Without atmosd no page can be relied on, so each says so, once it is more than a restart.
#[test]
fn a_lost_atmosd_is_told_on_every_page() {
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        rt.poll = Some(atmos::live::poll);
        let told = |rt: &Runtime<AppState>| {
            rt.elements().iter().any(|e| e.path.ends_with("/gone/labels") && e.role == "alert")
        };
        let wait = |rt: &mut Runtime<AppState>, frames: usize| (0..frames).for_each(|_| _ = rt.frame(1.0 / 60.0));
        rt.state.metrics.lose(Some("the Atmos service stopped"));
        rt.invalidate();
        wait(&mut rt, 60);
        rt.state.metrics.lose(None);
        wait(&mut rt, 180);
        assert!(!told(&rt), "a restart is told");

        rt.state.metrics.lose(Some("run `just build` and see"));
        rt.invalidate();
        wait(&mut rt, 60);
        assert!(!told(&rt), "told too soon");
        wait(&mut rt, 120);
        assert!(told(&rt));
        assert!(texts(&rt).iter().any(|t| t.contains("Run just build and see. Until the connection is back")));
        press(&mut rt, "nav-home");
        assert!(told(&rt), "only on one page");
        let all = rt.elements();
        let rect = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap().rect;
        let ([x, y, w, h], button, title) = (rect("/gone"), rect("/try-again"), rect("/page-header"));
        assert!(button[0] >= x && button[0] + button[2] <= x + w && x + w <= width);
        assert!(y + h <= title[1], "it lies over the page");

        press(&mut rt, "try-again");
        assert!(rt.state.metrics.retrying() && texts(&rt).contains(&"Trying…".into()));
        // The next failure ends the try, and the button is there for another.
        rt.state.metrics.lose(Some("the Atmos service did not answer"));
        rt.invalidate();
        settle(&mut rt);
        assert!(told(&rt) && texts(&rt).contains(&"Try again".into()));
        rt.state.metrics.lose(None);
        rt.invalidate();
        settle(&mut rt);
        assert!(!told(&rt));
    }
}

/// The bar at the top says that values are live only once there are any, and why they aren't is
/// told in one place.
#[test]
fn the_status_is_true() {
    let status = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/live/status")).and_then(|e| e.text).unwrap()
    };
    let mut rt = app(AppState::default(), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    assert_eq!(status(&rt), "Connecting…");
    rt.state.metrics = machine(Hub::Home).metrics;
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(status(&rt), "Live");
    rt.state.metrics.lose(Some("the Atmos service did not answer"));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(status(&rt), "Connecting…");
    settle(&mut rt);
    assert_eq!(status(&rt), "Not connected");
    assert_eq!(texts(&rt).iter().filter(|t| t.contains("It did not answer")).count(), 1);
    rt.state.metrics.lose(None);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(status(&rt), "Live");
}

/// What can be done with the service is in the menu of the word that says how it is doing.
#[test]
fn the_service_has_a_menu() {
    let status = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/live/status")).and_then(|e| e.text).unwrap()
    };
    let is_open = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.key.as_deref() == Some("service-menu"));
    for size in [(1040.0, 720.0), (560.0, 420.0)] {
        let mut rt = app(machine(Hub::Home), size);
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, "live");
        let [x, y, w, h] = rect_of(&rt, "/service-menu");
        assert!(x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1, "{size:?}: {x} {y} {w} {h}");

        // The switch stays open to show what it did.
        let on = rt.state.metrics.flag(Metric::HistoryCollecting).unwrap();
        press(&mut rt, "service-collect");
        assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "history.collecting", "value": !on}));
        assert!(is_open(&rt));
        // Nothing is cut short.
        press(&mut rt, "service-restart");
        assert!(rt.state.metrics.unsent.is_empty() && is_open(&rt));
        rt.state.metrics.answer(1_000_001, Ok(Default::default()));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "service-restart");
        assert_eq!(asked(&mut rt)["op"], "daemon.stop");
        assert!(!is_open(&rt));
        rt.state.metrics.lose(Some("the Atmos service stopped"));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(status(&rt), "Restarting…");
    }

    // From the keyboard, and Escape closes it.
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "live");
    (0..3).for_each(|_| key(&mut rt, Key::Down));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "log"}));
    press(&mut rt, "live");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!is_open(&rt));

    // When it is gone it can be started, and its log says why. It is told as it is written, in full.
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.state.metrics.lose(Some("the Atmos service stopped"));
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "live");
    assert!(
        texts(&rt).iter().any(|t| t == "It stopped. Until the connection is back, changes fail."),
        "{:?}",
        texts(&rt)
    );
    press(&mut rt, "service-collect");
    assert!(rt.state.metrics.unsent.is_empty());
    press(&mut rt, "service-log");
    assert_eq!(asked(&mut rt), json!({"op": "log"}));
    press(&mut rt, "live");
    press(&mut rt, "service-start");
    assert!(rt.state.metrics.retrying() && !is_open(&rt));
}

/// One that is there and doesn't answer can only be restarted: from its menu and from the notice.
#[test]
fn a_service_that_hangs_can_be_restarted() {
    for from in ["menu", "notice"] {
        let mut rt = app(machine(Hub::Home), (560.0, 720.0));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.lose(Some("the Atmos service stopped answering"));
        rt.invalidate();
        (0..2).for_each(|_| settle(&mut rt));
        let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
        assert!(says(&rt, "Not connected") && says(&rt, "Restart service") && !says(&rt, "Try again"));
        if from == "menu" {
            press(&mut rt, "live");
            assert!(!says(&rt, "Start the service"));
            press(&mut rt, "service-restart");
        } else {
            press(&mut rt, "try-again");
        }
        assert_eq!(asked(&mut rt)["op"], "daemon.stop");
        settle(&mut rt);
        assert_eq!(texts(&rt).iter().filter(|t| *t == "Restarting…").count(), 2, "{from}");
        press(&mut rt, "try-again");
        assert!(rt.state.metrics.unsent.is_empty(), "it is asked twice");
    }
}

/// A window that was open during an install can only be reopened, which it does by itself. Trying again is no use.
#[test]
fn a_window_from_before_an_update_can_be_reopened() {
    for from in ["service-reopen", "try-again"] {
        let mut rt = app(machine(Hub::Sound), (560.0, 720.0));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.lose(Some("Atmos was updated while it was open"));
        rt.invalidate();
        (0..2).for_each(|_| settle(&mut rt));
        let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
        assert!(says(&rt, "Reopen Atmos") && !says(&rt, "Try again"), "{:?}", texts(&rt));
        if from == "service-reopen" {
            press(&mut rt, "live");
            let about = "Atmos was updated while it was open. Until you reopen it, changes fail.";
            assert!(says(&rt, about) && !says(&rt, "Start the service"), "{:?}", texts(&rt));
        }
        press(&mut rt, from);
        settle(&mut rt);
        // This program was not replaced, so there is nothing to start.
        let told = &rt.state.toasts.all[0].text;
        assert!(told.starts_with("Atmos couldn't be reopened: the new version was not found."), "{told}");
        assert!(rt.state.overlay.is_none() && !rt.state.metrics.retrying(), "{from}");
    }
}

/// The dot beats while there is something to be live about and somebody to see it.
#[test]
fn the_dot_beats_now_and_then() {
    let beats = |rt: &mut Runtime<AppState>| {
        let had = rt.state.beats;
        (0..16).for_each(|_| settle(rt));
        rt.state.beats - had
    };
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let dot = rect_of(&rt, "/live/dot");
    assert!((2..=3).contains(&beats(&mut rt)));
    assert_eq!(rect_of(&rt, "/live/dot"), dot);
    rt.state.metrics.put(Metric::AccessibilityReduceMotion, single(State::Ok, Value::Flag(true)));
    assert_eq!(beats(&mut rt), 0);
    rt.state.metrics.put(Metric::AccessibilityReduceMotion, single(State::Ok, Value::Flag(false)));
    assert!(beats(&mut rt) > 0);
    rt.state.away = true;
    assert_eq!(beats(&mut rt), 0);
}

#[test]
fn collecting_is_a_setting() {
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::HistoryCollecting, single(State::Ok, Value::Flag(true)));
    let mut rt = app(s, (1040.0, 6000.0));
    assert_eq!(role(&rt, "history.collecting"), "switch");
    press(&mut rt, "history.collecting");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "history.collecting", "value": false}));
    assert_eq!(rt.state.metrics.work("history.collecting"), Some(&Work::Busy));
}

/// Without atmosd nothing is on its way, so nothing may look as if it were, or keep the window
/// drawing.
#[test]
fn without_atmosd_nothing_pretends_to_load() {
    for &hub in Hub::ALL {
        let mut s = AppState { active_hub: hub, ..AppState::default() };
        s.metrics.lose(Some("the Atmos service is not running"));
        s.gone = Some((0.0, true));
        let rt = app(s, (1040.0, 3000.0));
        assert_eq!(placeholders(&rt), 0, "{hub:?}");
        assert!(rt.elements().iter().all(|e| e.loop_phase.is_none()), "{hub:?} keeps moving");
        // Nor sound as if one only had to wait.
        let says = match hub {
            Hub::Home | Hub::Monitor | Hub::Displays => "Couldn't be read",
            Hub::Software | Hub::Services => "This list couldn't be read.",
            _ => continue,
        };
        assert!(texts(&rt).iter().any(|t| t == says), "{hub:?}: {:?}", texts(&rt));
    }
}

/// The word that atmosd is gone leaves the page more room than it takes, whatever the reason.
#[test]
fn a_lost_atmosd_leaves_room_for_the_page() {
    for window in SMALL {
        let mut s = machine(Hub::Home);
        text_size(&mut s, 20.0);
        s.metrics.lose(Some(&long_reason()));
        s.gone = Some((0.0, true));
        let mut rt = app(s, window);
        settle(&mut rt);
        let (page, alert, button) = (rect_of(&rt, "/page-area"), rect_of(&rt, "/gone"), rect_of(&rt, "/try-again"));
        assert!(page[3] > alert[3], "{window:?}: {alert:?} leaves {page:?}");
        assert!(button[0] + button[2] <= alert[0] + alert[2] && alert[0] + alert[2] <= window.0, "{window:?}");
        let about = rect_of(&rt, "/gone about");
        rt.pointer_move(about[0] + 5.0, about[1] + 5.0);
        settle(&mut rt);
        let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
        assert!(tip.is_some_and(|tip| tip.ends_with("changes fail.")), "{window:?}");
    }
}

/// The page makes room for the word that atmosd is gone, and is never seen through it.
#[test]
fn a_lost_atmosd_pushes_the_page_without_covering_it() {
    for reduced in [false, true] {
        let mut s = machine(Hub::Input);
        s.metrics.put(
            Metric::AccessibilityReduceMotion,
            serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": reduced}})).unwrap(),
        );
        let mut rt = app(s, (1040.0, 720.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let top = rect_of(&rt, "/page-area")[1];
        let mut took = Vec::new();
        for lost in [true, false] {
            rt.state.metrics.lose(lost.then_some("the Atmos service stopped"));
            rt.state.gone = lost.then_some((0.0, true)).or(rt.state.gone);
            rt.invalidate();
            let mut last = rect_of(&rt, "/page-area")[1];
            let mut moved = 0;
            for frame in 1..=60 {
                rt.frame(1.0 / 60.0);
                let page = rect_of(&rt, "/page-area")[1];
                if (page - last).abs() > 0.5 {
                    moved = frame;
                }
                last = page;
                let alert = rt.elements().into_iter().find(|e| e.path.ends_with("/gone") && e.visible[3] > 0.0);
                let below = alert.map_or(0.0, |e| e.visible[1] + e.visible[3]);
                assert!(below <= page + 1.0, "frame {frame}: it reaches {below}, the page starts at {page}");
            }
            assert_eq!(last > top + 40.0, lost);
            took.push(moved);
        }
        if reduced {
            assert!(took.iter().all(|&n| n <= 2), "{took:?} frames with reduced motion");
        } else {
            assert!(took[1] < took[0] && took[0] <= 30, "{took:?} frames to come and to go");
        }
    }
}

/// The banner tells that atmosd is gone. Below it every page stays as it was, and no row says it again.
#[test]
fn a_lost_atmosd_leaves_the_rows_alone() {
    for hub in Hub::ALL {
        let mut rt = app(machine(*hub), (1040.0, 900.0));
        let page = |rt: &Runtime<AppState>| {
            let on = |path: &str| path.contains(&format!("/hub-{}/", hub.slug()));
            rt.elements().into_iter().filter(|e| on(&e.path)).map(|e| (e.path, e.rect, e.text)).collect::<Vec<_>>()
        };
        let before = page(&rt);
        rt.state.metrics.lose(Some("the Atmos service stopped"));
        rt.invalidate();
        settle(&mut rt);
        let after = page(&rt);
        let changed = before.iter().zip(&after).find(|(before, after)| before != after);
        assert!(changed.is_none() && before.len() == after.len(), "{hub:?}: {changed:?}");
    }
}

/// Without atmosd a change would only fail. So nothing on any page takes one, nor opens a dialog for it, but
/// what works without atmosd still does.
#[test]
fn without_atmosd_nothing_offers_a_change() {
    let gone = |hub: Hub| {
        let mut s = machine(hub);
        s.metrics.lose(Some("the Atmos service stopped"));
        s.gone = Some((0.0, true));
        s
    };
    for &hub in Hub::ALL {
        let able = |rt: &Runtime<AppState>| {
            let on = format!("/hub-{}/", hub.slug());
            let all = rt.elements().into_iter().filter(|e| e.path.contains(&on) && e.focusable && !e.inert);
            all.filter_map(|e| Some((e.key?, e.role))).collect::<Vec<_>>()
        };
        let size = (1040.0, 9000.0);
        let (with, without) = (able(&app(machine(hub), size)), able(&app(gone(hub), size)));
        assert!(without.len() <= with.len(), "{hub:?}");
        for (key, role) in without {
            assert!(
                !["switch", "slider", "radio", "combobox"].contains(&role) || key.contains("span"),
                "{hub:?}: {key}"
            );
            let mut rt = app(gone(hub), size);
            press(&mut rt, &key);
            // How the window itself shows things is up to it, and atmosd is only told.
            let own = |body: &Json| atmos::pages::OWN.iter().any(|metric| body["key"] == metric.name());
            assert!(rt.state.metrics.unsent.iter().all(own), "{hub:?}: {key} asks for something");
            assert!(
                !matches!(rt.state.overlay, Some(atmos::state::Overlay::Dialog(..))),
                "{hub:?}: {key} opens a dialog"
            );
        }
    }
}

/// The line below the name of the machine says what is known of it, without a mark for what isn't.
#[test]
fn the_machine_is_told_as_far_as_it_is_known() {
    let system = |unknown: &[Metric]| {
        let mut s = machine(Hub::Hardware);
        for &metric in unknown {
            s.metrics.put(metric, reading(State::Failed, []));
        }
        let rt = app(s, (1040.0, 900.0));
        rt.elements().into_iter().find(|e| e.path.ends_with("/identity/system")).and_then(|e| e.text)
    };
    let whole = system(&[]).unwrap();
    let (host, kernel) = whole.split_once(" · ").unwrap();
    assert!(kernel.starts_with("Linux 7"), "{whole}");
    assert_eq!(system(&[Metric::SystemHostname]).as_deref(), Some(kernel));
    assert_eq!(system(&[Metric::SystemKernel]).as_deref(), Some(host));
    assert_eq!(system(&[Metric::SystemHostname, Metric::SystemKernel]), None);
}

/// A control that is off fades as a whole. Each part faded by itself, the bar would show through the knob.
#[test]
fn a_control_that_is_off_fades_as_a_whole() {
    let mut s = machine(Hub::Input);
    s.metrics.lose(Some("the Atmos service stopped"));
    s.gone = Some((0.0, true));
    let rt = app(s, (1040.0, 3000.0));
    let all = rt.elements();
    let of = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}"));
    let slider = of("/input.sensitivity/control");
    assert!((slider.opacity - 0.5).abs() < 0.01, "{}", slider.opacity);
    // Its name stays easy to read.
    let name = all.iter().find(|e| e.text.as_deref() == Some("Pointer speed")).unwrap();
    assert!((name.opacity - 1.0).abs() < 0.01);
}

/// What can't be used any more has the keyboard focus again once atmosd is back. What still works keeps it.
#[test]
fn the_focus_waits_for_atmosd() {
    let focus = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
    let lose = |rt: &mut Runtime<AppState>, reason: Option<&str>| {
        rt.state.metrics.lose(reason);
        rt.state.gone = reason.map(|_| (0.0, true));
        rt.invalidate();
        (0..3).for_each(|_| _ = rt.frame(1.0 / 60.0));
    };
    let stopped = Some("the Atmos service stopped");
    let (mut went, mut gone) = (Vec::new(), Vec::new());
    for hub in [Hub::Home, Hub::Input, Hub::Appearance, Hub::Services, Hub::Capture, Hub::Workspaces] {
        let mut rt = app(machine(hub), (1040.0, 5000.0));
        rt.on_key = Some(atmos::ui::on_key);
        for _ in 0..40 {
            key(&mut rt, Key::Tab);
            let had = focus(&rt).unwrap();
            lose(&mut rt, stopped);
            let now = focus(&rt).unwrap_or_default();
            if now != had {
                assert!(now.ends_with(" waits"), "{hub:?}: {had} loses it to {now:?}");
                went.push(had.clone());
            }
            lose(&mut rt, None);
            if focus(&rt).as_ref() != Some(&had) {
                gone.push((hub, had, focus(&rt)));
            }
        }
    }
    assert!(gone.is_empty(), "{gone:#?}");
    for kind in ["-slider", "-trigger", " button 0", "-default", " switch"] {
        assert!(went.iter().any(|key| key.ends_with(kind)), "{kind}: {went:?}");
    }
    assert!(went.iter().any(|key| key == Metric::InputNaturalScroll.name()), "{went:?}");

    // Who goes on to something else meanwhile stays there, and Tab leads to nothing that nobody sees.
    let mut rt = app(machine(Hub::Input), (1040.0, 900.0));
    press(&mut rt, Metric::InputNaturalScroll.name());
    lose(&mut rt, stopped);
    for _ in 0..60 {
        key(&mut rt, Key::Tab);
        assert!(!focus(&rt).unwrap().ends_with(" waits"));
    }
    while !focus(&rt).unwrap().starts_with("nav-") {
        key(&mut rt, Key::Tab);
    }
    let there = focus(&rt);
    lose(&mut rt, None);
    assert_eq!(focus(&rt), there);
}

/// Nothing can be chosen from the menu of a setting without atmosd, so it closes. That of the service, which
/// brings it back, stays.
#[test]
fn a_menu_closes_when_nothing_in_it_works() {
    let open = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().any(|e| e.path.ends_with(end) && !e.exiting);
    let lose = |rt: &mut Runtime<AppState>, reason: Option<&str>| {
        rt.state.metrics.lose(reason);
        rt.invalidate();
        (0..2).for_each(|_| settle(rt));
    };
    let mut rt = app(machine(Hub::Defaults), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let (trigger, menu) = ("defaults.browser-trigger", "/defaults.browser-menu");
    press(&mut rt, trigger);
    assert!(open(&rt, menu));
    rt.state.metrics.lose(Some("the Atmos service stopped"));
    rt.invalidate();
    settle(&mut rt);
    assert!(open(&rt, menu), "it closes for what is only a restart");
    lose(&mut rt, Some("the Atmos service stopped"));
    assert!(!open(&rt, menu));
    lose(&mut rt, None);
    let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
    assert_eq!(focused.as_deref(), Some(trigger));

    press(&mut rt, "live");
    lose(&mut rt, Some("the Atmos service stopped"));
    assert!(open(&rt, "/service-menu"));
}

/// What failed for want of atmosd still says so once that is back, but no longer that it is gone.
#[test]
fn an_old_failure_is_not_told_as_news() {
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let (gone, was) = ("Not connected to the Atmos service.", "The Atmos service was not connected.");
    let row = Metric::InputSensitivity;
    let mut s = machine(Hub::Input);
    s.metrics.fail(row.name(), "not connected to the Atmos service".into());
    s.metrics.lose(Some("the Atmos service stopped"));
    let mut rt = app(s, (1040.0, 900.0));
    assert!(says(&rt, gone) && !says(&rt, was));
    rt.state.metrics.lose(None);
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, was) && !says(&rt, gone));
}

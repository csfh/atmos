//! The service behind the pages: its menu, and what is told when it is gone.

use rune::{Key, Runtime};
use serde_json::{Value as Json, json};

use super::{
    Atmosd, SMALL, State, app, asked, focused_key, key, long_reason, machine, placeholders, press, reading, rect_of,
    says, settle, text_size, texts, unknown, value,
};
use atmos::feed::{Lost, Work};
use atmos::{AppState, Hub};

/// Takes atmosd away, or brings it back.
fn lose_or_find(rt: &mut Runtime<AppState>, lost: bool) {
    if lost {
        rt.state.feed.lose(Lost::Stopped);
    } else {
        rt.state.feed.find();
    }
}

fn role(rt: &Runtime<AppState>, key: &str) -> String {
    rt.elements().iter().find(|e| e.path.ends_with(key)).unwrap_or_else(|| panic!("no {key}")).role.to_string()
}

/// Without atmosd no page can be relied on, so each says so, once it is more than a restart.
#[test]
fn a_lost_atmosd_is_told_on_every_page() {
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        let told = |rt: &Runtime<AppState>| {
            rt.elements().iter().any(|e| e.path.ends_with("/gone/labels") && e.role == "alert")
        };
        let wait = |rt: &mut Runtime<AppState>, frames: usize| (0..frames).for_each(|_| _ = rt.frame(1.0 / 60.0));
        rt.state.feed.lose(Lost::Stopped);
        rt.invalidate();
        wait(&mut rt, 60);
        rt.state.feed.find();
        wait(&mut rt, 180);
        assert!(!told(&rt), "a restart is told");

        rt.state.feed.lose(Lost::Stopped);
        rt.invalidate();
        wait(&mut rt, 60);
        assert!(!told(&rt), "told too soon");
        wait(&mut rt, 120);
        assert!(told(&rt));
        assert!(texts(&rt).iter().any(|t| t.contains("It stopped. Until the connection is back")));
        press(&mut rt, "nav-home");
        assert!(told(&rt), "only on one page");
        let all = rt.elements();
        let rect = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap().rect;
        let ([x, y, w, h], button, title) = (rect("/gone"), rect("/gone-reopen"), rect("/page-header"));
        assert!(button[0] >= x && button[0] + button[2] <= x + w && x + w <= width);
        assert!(y + h <= title[1], "it lies over the page");

        rt.state.feed.find();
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
    assert_eq!(status(&rt), "Connecting…");
    rt.state.feed = machine(Hub::Home).feed;
    settle(&mut rt);
    assert_eq!(status(&rt), "Live");
    rt.state.feed.lose(Lost::Stopped);
    settle(&mut rt);
    assert_eq!(status(&rt), "Connecting…");
    settle(&mut rt);
    assert_eq!(status(&rt), "Not connected");
    assert_eq!(texts(&rt).iter().filter(|t| t.contains("It stopped.")).count(), 1);
    rt.state.feed.find();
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
        press(&mut rt, "live");
        let [x, y, w, h] = rect_of(&rt, "/service-menu");
        assert!(x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1, "{size:?}: {x} {y} {w} {h}");

        // The switch stays open to show what it did.
        let on = rt.state.feed.reading("history.collecting").value().as_bool().unwrap();
        press(&mut rt, "service-collect");
        assert_eq!(asked(&rt), json!({"op": "metrics.set", "key": "history.collecting", "value": !on}));
        assert!(is_open(&rt));
        // Nothing is cut short.
        press(&mut rt, "service-restart");
        assert!(rt.state.feed.requests().is_empty() && is_open(&rt));
        rt.state.feed.answer(1_000_001, Ok(Default::default()));
        settle(&mut rt);
        press(&mut rt, "service-restart");
        assert_eq!(asked(&rt)["op"], "daemon.restart");
        settle(&mut rt);
        assert!(!is_open(&rt));
        assert_eq!(status(&rt), "Restarting…");
    }

    // From the keyboard, and Escape closes it.
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    press(&mut rt, "live");
    (0..3).for_each(|_| key(&mut rt, Key::Down));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    let sent = asked(&rt);
    assert_eq!((&sent["op"], &sent["key"]), (&json!("actions.run"), &json!("atmos.show_log")));
    press(&mut rt, "live");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!is_open(&rt));

    // Nothing can be asked of one that is gone. It is started along with a window.
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.state.feed.lose(Lost::Stopped);
    settle(&mut rt);
    press(&mut rt, "live");
    assert!(
        texts(&rt).iter().any(|t| t == "It stopped. Until the connection is back, changes fail."),
        "{:?}",
        texts(&rt)
    );
    for item in ["service-collect", "service-log"] {
        press(&mut rt, item);
        assert!(rt.state.feed.requests().is_empty() && is_open(&rt), "{item}");
    }
    assert!(texts(&rt).iter().any(|t| t == "Reopen Atmos"));
}

/// One that is there and doesn't answer is restarted without the window, which can't do anything about it.
#[test]
fn a_service_that_hangs_is_waited_for() {
    let mut rt = app(machine(Hub::Home), (560.0, 720.0));
    rt.state.feed.lose(Lost::Hangs);
    rt.invalidate();
    (0..2).for_each(|_| settle(&mut rt));
    let mentions = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t.contains(what));
    assert!(mentions(&rt, "It stopped answering. If that lasts, it is restarted.") && !mentions(&rt, "Reopen Atmos"));
    press(&mut rt, "live");
    press(&mut rt, "service-restart");
    assert!(rt.state.feed.requests().is_empty(), "it can't be asked");
}

/// A window that was open during an install can only be reopened: it closes, and says on which page to start anew.
#[test]
fn a_window_from_before_an_update_can_be_reopened() {
    for from in ["service-reopen", "gone-reopen"] {
        let mut rt = app(machine(Hub::Sound), (560.0, 720.0));
        rt.state.feed.lose(Lost::Updated);
        rt.invalidate();
        (0..2).for_each(|_| settle(&mut rt));
        assert!(says(&rt, "Reopen Atmos"), "{:?}", texts(&rt));
        if from == "service-reopen" {
            press(&mut rt, "live");
            let about = "Atmos was updated while it was open. Until you reopen it, changes fail.";
            assert!(says(&rt, about), "{:?}", texts(&rt));
        }
        assert!(rt.state.anew.is_none() && rt.shell_request.is_none(), "{from}");
        press(&mut rt, from);
        assert_eq!(rt.state.anew, Some(Hub::Sound), "{from}");
        assert!(rt.shell_request.is_some(), "{from} leaves the window open");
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
    let dot = rect_of(&rt, "/live/dot");
    assert!((2..=3).contains(&beats(&mut rt)));
    assert_eq!(rect_of(&rt, "/live/dot"), dot);
    rt.state.feed.put("accessibility.reduce_motion", value(true));
    assert_eq!(beats(&mut rt), 0);
    rt.state.feed.put("accessibility.reduce_motion", value(false));
    assert!(beats(&mut rt) > 0);
    rt.state.away = true;
    assert_eq!(beats(&mut rt), 0);
}

#[test]
fn collecting_is_a_setting() {
    let mut s = machine(Hub::Monitor);
    s.feed.put("history.collecting", value(true));
    let mut rt = app(s, (1040.0, 6000.0));
    assert_eq!(role(&rt, "history.collecting"), "switch");
    press(&mut rt, "history.collecting");
    assert_eq!(asked(&rt), json!({"op": "metrics.set", "key": "history.collecting", "value": false}));
    assert_eq!(rt.state.feed.work("history.collecting"), Some(&Work::Busy));
}

/// Without atmosd nothing is on its way, so nothing may look as if it were, or keep the window
/// drawing.
#[test]
fn without_atmosd_nothing_pretends_to_load() {
    for &hub in Hub::ALL {
        let mut s = unknown(hub);
        s.feed.lose(Lost::Stopped);
        s.gone = Some((0.0, true));
        let rt = app(s, (1040.0, 3000.0));
        assert_eq!(placeholders(&rt), 0, "{hub:?}");
        assert!(rt.elements().iter().all(|e| e.loop_phase.is_none()), "{hub:?} keeps moving");
        // Nor sound as if one only had to wait.
        if [Hub::Home, Hub::Monitor, Hub::Displays, Hub::Software, Hub::Services].contains(&hub) {
            assert!(texts(&rt).iter().any(|t| t.starts_with("Couldn't be read")), "{hub:?}: {:?}", texts(&rt));
        }
    }
}

/// The word that atmosd is gone leaves the page more room than it takes, whatever the reason.
#[test]
fn a_lost_atmosd_leaves_room_for_the_page() {
    for window in SMALL {
        let mut s = machine(Hub::Home);
        text_size(&mut s, 20.0);
        s.feed.lose(Lost::Failed(long_reason()));
        s.gone = Some((0.0, true));
        let mut rt = app(s, window);
        settle(&mut rt);
        let (page, alert, button) = (rect_of(&rt, "/page-area"), rect_of(&rt, "/gone"), rect_of(&rt, "/gone-reopen"));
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
        s.feed.put(
            "accessibility.reduce_motion",
            serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": reduced}})).unwrap(),
        );
        let mut rt = app(s, (1040.0, 720.0));
        settle(&mut rt);
        let top = rect_of(&rt, "/page-area")[1];
        let mut took = Vec::new();
        for lost in [true, false] {
            lose_or_find(&mut rt, lost);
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
        rt.state.feed.lose(Lost::Stopped);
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
        s.feed.lose(Lost::Stopped);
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
            let own = |body: &Json| body["key"].as_str().is_some_and(|key| key.starts_with("atmos."));
            assert!(rt.state.feed.requests().iter().all(own), "{hub:?}: {key} asks for something");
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
    let system = |unknown: &[&str]| {
        let mut s = machine(Hub::Hardware);
        for metric in unknown {
            s.feed.put(metric, reading(State::Failed, []));
        }
        let rt = app(s, (1040.0, 900.0));
        rt.elements().into_iter().find(|e| e.path.ends_with("/identity/system")).and_then(|e| e.text)
    };
    let whole = system(&[]).unwrap();
    let (host, kernel) = whole.split_once(" · ").unwrap();
    assert!(kernel.starts_with("Linux 7"), "{whole}");
    assert_eq!(system(&["system.hostname"]).as_deref(), Some(kernel));
    assert_eq!(system(&["system.kernel"]).as_deref(), Some(host));
    assert_eq!(system(&["system.hostname", "system.kernel"]), None);
}

/// A control that is off fades as a whole. Each part faded by itself, the bar would show through the knob.
#[test]
fn a_control_that_is_off_fades_as_a_whole() {
    let mut s = machine(Hub::Input);
    s.feed.lose(Lost::Stopped);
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
    let lose = |rt: &mut Runtime<AppState>, lost: bool| {
        lose_or_find(rt, lost);
        rt.state.gone = lost.then_some((0.0, true));
        rt.invalidate();
        (0..3).for_each(|_| _ = rt.frame(1.0 / 60.0));
    };
    let (mut went, mut gone) = (Vec::new(), Vec::new());
    for hub in [Hub::Home, Hub::Input, Hub::Appearance, Hub::Services, Hub::Capture, Hub::Workspaces] {
        let mut rt = app(machine(hub), (1040.0, 5000.0));
        for _ in 0..40 {
            key(&mut rt, Key::Tab);
            let had = focused_key(&rt).unwrap();
            lose(&mut rt, true);
            let now = focused_key(&rt).unwrap_or_default();
            if now != had {
                assert!(now.ends_with(" waits"), "{hub:?}: {had} loses it to {now:?}");
                went.push(had.clone());
            }
            lose(&mut rt, false);
            if focused_key(&rt).as_ref() != Some(&had) {
                gone.push((hub, had, focused_key(&rt)));
            }
        }
    }
    assert!(gone.is_empty(), "{gone:#?}");
    for kind in ["-slider", "-trigger", " button 0", "-default", " switch"] {
        assert!(went.iter().any(|key| key.ends_with(kind)), "{kind}: {went:?}");
    }
    assert!(went.iter().any(|key| key == "input.natural_scroll"), "{went:?}");

    // Who goes on to something else meanwhile stays there, and Tab leads to nothing that nobody sees.
    let mut rt = app(machine(Hub::Input), (1040.0, 900.0));
    press(&mut rt, "input.natural_scroll");
    lose(&mut rt, true);
    for _ in 0..60 {
        key(&mut rt, Key::Tab);
        assert!(!focused_key(&rt).unwrap().ends_with(" waits"));
    }
    while !focused_key(&rt).unwrap().starts_with("nav-") {
        key(&mut rt, Key::Tab);
    }
    let there = focused_key(&rt);
    lose(&mut rt, false);
    assert_eq!(focused_key(&rt), there);
}

/// Nothing can be chosen from the menu of a setting without atmosd, so it closes. That of the service, which
/// brings it back, stays.
#[test]
fn a_menu_closes_when_nothing_in_it_works() {
    let open = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().any(|e| e.path.ends_with(end) && !e.exiting);
    let lose = |rt: &mut Runtime<AppState>, lost: bool| {
        lose_or_find(rt, lost);
        rt.invalidate();
        (0..2).for_each(|_| settle(rt));
    };
    let mut rt = app(machine(Hub::Defaults), (1040.0, 900.0));
    let (trigger, menu) = ("defaults.browser-trigger", "/defaults.browser-menu");
    press(&mut rt, trigger);
    assert!(open(&rt, menu));
    rt.state.feed.lose(Lost::Stopped);
    settle(&mut rt);
    assert!(open(&rt, menu), "it closes for what is only a restart");
    lose(&mut rt, true);
    assert!(!open(&rt, menu));
    lose(&mut rt, false);
    let on_focus = focused_key(&rt);
    assert_eq!(on_focus.as_deref(), Some(trigger));

    press(&mut rt, "live");
    lose(&mut rt, true);
    assert!(open(&rt, "/service-menu"));
}

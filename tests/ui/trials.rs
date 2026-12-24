//! Changes that go back by themselves unless they are kept.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{
    SMALL, announced, app, asked, key, long_reason, machine, on_trial, press, reading, rect_of, settle, text_size,
    texts,
};
use atmos::metrics::{Metric, Reading, State, Work};
use atmos::state::Toast;
use atmos::{AppState, Hub};

/// A change on trial can be kept or taken back from any page.
#[test]
fn a_trial_asks_whether_to_keep_it() {
    let mut s = machine(Hub::Home);
    let until =
        (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() + 9_500) as f64;
    let rows = vec![json!({"name": "input.layout", "until": until})];
    s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    assert!(texts(&rt).iter().any(|t| t == "It is undone in 10 seconds." || t == "It is undone in 9 seconds."));
    press(&mut rt, "trial-keep");
    assert_eq!(asked(&mut rt), json!({"op": "trials.keep", "key": "input.layout"}));
}

/// Whoever swaps the buttons of the mouse is asked, in words of its own, and gets the keyboard back
/// to the switch.
#[test]
fn swapped_mouse_buttons_are_on_trial() {
    let on = |rt: &Runtime<AppState>| {
        rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default()
    };
    let mut s = machine(Hub::Input);
    on_trial(&mut s);
    let mut trials = s.metrics.get(Metric::AtmosTrials).clone();
    trials.rows[0]["name"] = json!("input.left_handed");
    s.metrics.put(Metric::AtmosTrials, trials);
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    assert!(rt.find("input.left_handed").is_some());
    assert!(texts(&rt).iter().any(|t| t == "Keep the mouse buttons like this?"), "{:?}", texts(&rt));
    while on(&rt) != "trial-undo" {
        key(&mut rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
    }
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), json!({"op": "trials.undo", "key": "input.left_handed"}));
    rt.state.metrics.put(Metric::AtmosTrials, reading(State::Ok, []));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(on(&rt), "input.left_handed");
}

/// A screen reader is told of a trial once, not with every second, and of an answer to it. Once
/// one is chosen the buttons wait, and what became of it isn't told of the next trial.
#[test]
fn a_trial_is_told_once_and_answered_once() {
    let end = |s: &mut AppState| {
        s.metrics.put(Metric::AtmosTrials, Reading { rows: Vec::new(), ..reading(State::Ok, []) });
        s.metrics.forget_trials(&[]);
    };
    let ends_in = |s: &mut AppState, ms: u128| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let rows = vec![json!({"name": "input.layout", "until": (now + ms) as f64})];
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
    };
    let mut s = machine(Hub::Home);
    ends_in(&mut s, 19_500);
    let mut rt = app(s, (1040.0, 900.0));
    let told = announced(&rt);
    assert_eq!(told, ["Keep the new keyboard layout? It is undone automatically unless you keep it."]);
    ends_in(&mut rt.state, 500);
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).contains(&"It is undone in 1 second.".into()));
    assert_eq!(announced(&rt), told);

    press(&mut rt, "trial-keep");
    assert_eq!(asked(&mut rt)["op"], "trials.keep");
    assert_eq!(rt.state.metrics.work("trial input.layout"), Some(&Work::Busy));
    press(&mut rt, "trial-keep");
    press(&mut rt, "trial-undo");
    assert!(rt.state.metrics.unsent.is_empty(), "it is asked twice");

    rt.state.metrics.fail("trial input.layout", "no such trial".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), [format!("No such trial. {}", told[0])]);
    end(&mut rt.state);
    ends_in(&mut rt.state, 19_500);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), told, "an old answer is told of a new trial");
}

/// The bar that asks whether to keep a change leaves the page its room, though undoing it failed
/// for a reason that goes on and on. Pointing at that tells the rest.
#[test]
fn a_failed_trial_leaves_room_for_the_page() {
    for window in SMALL {
        for searching in [false, true] {
            let mut s = machine(Hub::Home);
            text_size(&mut s, 20.0);
            if searching {
                s.open_search();
            }
            on_trial(&mut s);
            s.metrics.fail("trial input.layout", long_reason());
            let mut rt = app(s, window);
            settle(&mut rt);
            let (page, bar) = (rect_of(&rt, "/page-area"), rect_of(&rt, "/trial-input.layout"));
            assert!(page[3] > bar[3], "{window:?}, searching {searching}: {bar:?} leaves {page:?}");
            let why = rect_of(&rt, "/trial input.layout failed");
            rt.pointer_move(why[0] + 5.0, why[1] + 5.0);
            settle(&mut rt);
            let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
            assert!(tip.is_some_and(|tip| tip.ends_with("left on device.")), "{window:?}");
        }
    }
}

/// So does the bar about a change on trial, from below. It ends with the window.
#[test]
fn a_trial_pushes_the_page_without_covering_anything() {
    let mut rt = app(machine(Hub::Input), (1040.0, 720.0));
    settle(&mut rt);
    let end = |rt: &Runtime<AppState>| rect_of(rt, "/page-area")[1] + rect_of(rt, "/page-area")[3];
    let all = end(&rt);
    for asks in [true, false] {
        if asks {
            on_trial(&mut rt.state);
        } else {
            rt.state.metrics.put(Metric::AtmosTrials, Reading { rows: Vec::new(), ..reading(State::Ok, []) });
        }
        rt.invalidate();
        for frame in 1..=60 {
            rt.frame(1.0 / 60.0);
            let bar = rt.elements().into_iter().find(|e| e.path.ends_with("/trial-input.layout") && e.visible[3] > 0.0);
            let Some([_, top, _, height]) = bar.map(|e| e.visible) else { continue };
            assert!(top >= end(&rt) - 1.0, "frame {frame}: it starts at {top}, the page ends at {}", end(&rt));
            let below = 720.0;
            assert!(top + height <= below + 1.0, "frame {frame}: it reaches {}, past {below}", top + height);
        }
        assert_eq!(end(&rt) < all - 40.0, asks);
    }
}

/// The bar asks about what was changed, with the names and the values that its menu has.
#[test]
fn a_trial_speaks_as_the_menu_does() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let long = "Dell U2720Q: 1920 × 1080 at 60 Hz → 1920 × 1080 at 50 Hz";
    for (action, change, asks, told) in [
        ("rotation", "Dell: 0° → 90°", "Keep the new rotation?", "Dell: None → 90°"),
        ("rotation", "Dell: 90° → 0°", "Keep the new rotation?", "Dell: 90° → None"),
        ("mode", long, "Keep the new refresh rate?", "Dell U2720Q: 60 Hz → 50 Hz"),
        ("scale", "Dell: 1× → 2×", "Keep the new scale?", "Dell: 1× → 2×"),
    ] {
        let mut s = machine(Hub::Home);
        let rows =
            vec![json!({"name": format!("displays.set_{action} DP-2"), "until": now + 9_500.0, "change": change})];
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
        let all = texts(&app(s, (1040.0, 720.0)));
        assert!(all.iter().any(|t| t == asks) && all.iter().any(|t| t == told), "{change}: {all:?}");
    }
}

/// Each display is on trial by itself, and the bar says which it is and what has changed.
#[test]
fn a_trial_says_which_display_it_is() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let (own, dell) = ("Built-in display: 1.57× → 2×", "Dell U2720Q: 3840 × 2160 at 60 Hz → 1920 × 1080 at 60 Hz");
    let rows = vec![
        json!({"name": "displays.set_scale eDP-1", "until": now + 9_500.0, "change": own}),
        json!({"name": "displays.set_mode DP-2", "until": now + 14_500.0, "change": dell}),
    ];
    for window in [(1040.0, 720.0), (560.0, 480.0)] {
        let mut s = machine(Hub::Displays);
        s.metrics.put(Metric::AtmosTrials, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let mut rt = app(s, window);
        let all = texts(&rt);
        assert!(all.contains(&own.into()) && all.contains(&dell.into()), "{all:?}");
        let told = announced(&rt).join(" ");
        assert!(told.contains("Built-in display: 1.57× to 2×. It is undone automatically"), "{told}");
        // Neither covers the other, and all of what changed can be read.
        let (first, second) =
            (rect_of(&rt, "/trial-displays.set_scale eDP-1"), rect_of(&rt, "/trial-displays.set_mode DP-2"));
        assert!(first[1] + first[3] <= second[1] + 0.6 && second[1] + second[3] <= window.1, "{first:?} {second:?}");
        let (words, keep) = (rect_of(&rt, "DP-2/labels"), rect_of(&rt, "DP-2/trial-keep"));
        assert!(words[0] + words[2] <= keep[0] && keep[0] + keep[2] <= window.0, "{words:?} {keep:?}");
        press(&mut rt, "trial-keep");
        assert_eq!(asked(&mut rt), json!({"op": "trials.keep", "key": "displays.set_scale eDP-1"}));
    }
}

/// There are seconds to answer what is on trial, so keys do from anywhere: the one that ends first.
#[test]
fn keys_answer_what_is_on_trial() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let (first, second) = ("displays.set_scale eDP-1", "displays.set_scale DP-2");
    let trials = |s: &mut AppState, names: &[&str]| {
        let row = |(i, name): (usize, &&str)| json!({"name": name, "until": now + 9_500.0 + i as f64 * 3000.0});
        let rows = names.iter().enumerate().map(row).collect();
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
        let open = s.metrics.table();
        s.metrics.forget_trials(&open);
    };
    let ctrl = |rt: &mut Runtime<AppState>, key: Key| {
        rt.key(KeyEvent { key, mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    for (key_, op) in [(Key::Enter, "trials.keep"), (Key::Command('z'), "trials.undo")] {
        let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        ctrl(&mut rt, key_.clone());
        assert!(rt.state.metrics.unsent.is_empty(), "nothing is on trial");

        trials(&mut rt.state, &[first, second]);
        rt.invalidate();
        settle(&mut rt);
        // The bar says so once, for the one that is meant.
        let says = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == "Ctrl Enter" || *t == "Ctrl Z").count();
        assert_eq!(says(&rt), 2);
        let buttons = |rt: &Runtime<AppState>| {
            ["undo", "keep"].map(|does| rect_of(rt, &format!("/trial-displays.set_scale DP-2/trial-{does}")))
        };
        let were = buttons(&rt);
        // Not while a menu covers it. Closing that leaves the focus on what opened it.
        press(&mut rt, "list displays.connected eDP-1 Scale-trigger");
        ctrl(&mut rt, key_.clone());
        assert!(rt.state.metrics.unsent.is_empty() && rt.state.overlay.is_some());
        key(&mut rt, Key::Escape);
        ctrl(&mut rt, key_.clone());
        assert_eq!(asked(&mut rt), json!({"op": op, "key": first}));
        ctrl(&mut rt, key_.clone());
        assert!(rt.state.metrics.unsent.is_empty(), "it is asked twice");
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        trials(&mut rt.state, &[second]);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!((says(&rt), buttons(&rt)), (2, were), "they move from under the pointer");
        ctrl(&mut rt, key_.clone());
        assert_eq!(asked(&mut rt), json!({"op": op, "key": second}));
        // A small window has no room to say it.
        rt.set_viewport((560.0, 900.0), 1.0);
        settle(&mut rt);
        assert_eq!(says(&rt), 0);
    }
}

/// What was pressed in a bar goes with it, so the keyboard goes on to the next bar, then to what
/// made the change, or else to the page. It doesn't start over at the search.
#[test]
fn the_keyboard_goes_on_when_a_bar_goes() {
    let end = |path: &str| path.rsplit('/').next().unwrap().to_string();
    let at = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).map(|e| e.path.clone());
    let tab_to = |rt: &mut Runtime<AppState>, key_: &str| {
        for _ in 0..200 {
            key(rt, Key::Tab);
            if at(rt).is_some_and(|path| end(&path) == key_) {
                return;
            }
        }
        panic!("{key_} isn't reached");
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let put = |s: &mut AppState, names: &[&str]| {
        let change = "Built-in display: 2256 × 1504 at 60 Hz → 2256 × 1504 at 48 Hz";
        let rows = names.iter().map(|name| json!({"name": name, "until": now + 14_000.0, "change": change})).collect();
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
        let open = s.metrics.table();
        s.metrics.forget_trials(&open);
    };
    let (scale, turn) = ("displays.set_scale eDP-1", "displays.set_rotation eDP-1");
    for (hub, trials, then) in [
        (Hub::Displays, &[scale, turn][..], "list displays.connected eDP-1 Rotation-trigger"),
        (Hub::Displays, &[turn, scale], "list displays.connected eDP-1 Scale-trigger"),
        (Hub::Displays, &["displays.set_mode eDP-1"], "list displays.connected eDP-1 Refresh rate-trigger"),
        (Hub::Input, &["input.layout"], "input.layout-trigger"),
    ] {
        let mut s = machine(hub);
        put(&mut s, trials);
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        tab_to(&mut rt, "trial-keep");
        for i in 0..trials.len() {
            key(&mut rt, Key::Text(" ".into()));
            assert_eq!(asked(&mut rt)["key"], json!(trials[i]));
            rt.state.metrics.answer(1_000_001 + i as u32, Ok(String::new()));
            put(&mut rt.state, &trials[i + 1..]);
            rt.invalidate();
            settle(&mut rt);
            match trials.get(i + 1) {
                Some(next) => {
                    let path = at(&rt).expect("nothing has the focus");
                    assert!(path.contains(&format!("/trial-{next}/")), "{path}");
                    tab_to(&mut rt, "trial-keep");
                }
                None => assert_eq!(at(&rt).map(|path| end(&path)).as_deref(), Some(then)),
            }
        }
    }

    // One about another page leaves it on this one, and so does the strip about atmosd.
    let on_page = |rt: &Runtime<AppState>| at(rt).is_some_and(|path| path.contains("/page-area/"));
    let mut s = machine(Hub::Windows);
    put(&mut s, &[scale]);
    let mut rt = app(s, (1040.0, 900.0));
    tab_to(&mut rt, "trial-undo");
    put(&mut rt.state, &[]);
    rt.invalidate();
    settle(&mut rt);
    assert!(on_page(&rt), "{:?}", at(&rt));
    let mut s = machine(Hub::Windows);
    s.metrics.lose(Some("the Atmos service stopped"));
    s.gone = Some((0.0, true));
    let mut rt = app(s, (1040.0, 900.0));
    tab_to(&mut rt, "try-again");
    rt.state.metrics.lose(None);
    rt.state.gone = None;
    rt.invalidate();
    settle(&mut rt);
    assert!(on_page(&rt), "{:?}", at(&rt));

    // And a message in the corner: to the next one, and then to the page.
    let toast = |key: &str| Toast { key: key.into(), hub: Hub::Sound, text: "No".into(), failed: true, until: None };
    let mut s = machine(Hub::Windows);
    s.toasts = vec![toast("audio.volume"), toast("audio.mute")];
    let mut rt = app(s, (1040.0, 900.0));
    tab_to(&mut rt, "toast-close");
    for left in [1, 0] {
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.toasts.len(), left);
        let path = at(&rt).expect("nothing has the focus");
        assert_eq!(path.contains("/toast-"), left > 0, "{path}");
        assert!(left > 0 || on_page(&rt), "{path}");
        if left > 0 {
            tab_to(&mut rt, "toast-close");
        }
    }
}

/// The bar that asks whether to keep a change fades in as one: what is in it can be read soon.
#[test]
fn the_bar_fades_in_as_one() {
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    on_trial(&mut rt.state);
    rt.invalidate();
    (0..4).for_each(|_| {
        rt.frame(1.0 / 60.0);
    });
    let all = rt.elements();
    let of = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).opacity;
    let bar = of("/trial-input.layout");
    assert!(bar < 0.9, "{bar}");
    for part in ["/labels/what", "/labels/left", "/trial-undo/label", "/trial-undo/keys", "/trial-keep/label"] {
        let end = format!("trial-input.layout{part}");
        assert!((of(&end) - bar).abs() < 0.01, "{part}: {} is not {bar}", of(&end));
    }
}

/// The question is as wide as the page above it, also in a window that is wider than that.
#[test]
fn the_question_is_in_line_with_the_page() {
    for width in [560.0, 1040.0, 1800.0] {
        let mut s = machine(Hub::Input);
        on_trial(&mut s);
        let rt = app(s, (width, 900.0));
        let (bar, row) = (rect_of(&rt, "/trial-input.layout"), rect_of(&rt, "/input.layout"));
        assert!(bar[0] <= row[0] && bar[0] + bar[2] >= row[0] + row[2], "{width}: {bar:?} and {row:?}");
        assert!(bar[2] <= 720.5 && bar[1] + bar[3] < 900.0, "{width}: {bar:?}");
    }
}

/// Without atmosd nobody can answer, and as it ends it takes back what is on trial. So nothing is
/// asked while it is gone.
#[test]
fn nothing_is_asked_while_atmosd_is_gone() {
    let mut s = machine(Hub::Input);
    on_trial(&mut s);
    let asks = s.metrics.get(Metric::AtmosTrials).clone();
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let shown = |rt: &Runtime<AppState>| rt.find("trial-keep").is_some();
    assert!(shown(&rt));

    rt.state.metrics.lose(Some("the Atmos service stopped"));
    rt.invalidate();
    settle(&mut rt);
    assert!(!shown(&rt), "it asks what nobody can answer");
    rt.key(KeyEvent { key: Key::Enter, mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    assert!(rt.state.metrics.unsent.is_empty());

    // One that was only out of reach still has it on trial.
    rt.state.metrics.lose(None);
    rt.state.metrics.put(Metric::AtmosTrials, asks);
    rt.invalidate();
    settle(&mut rt);
    assert!(shown(&rt));
}

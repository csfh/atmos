//! Sliders, with the pointer and the keyboard.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{
    Atmosd, Reading, State, app, asked, charts_of, key, machine, plain, press, range, reading, rect_of, says, settle,
    showing, spoken, text_size, texts, value, write,
};
use atmos::{AppState, Hub};

#[test]
fn a_slider_sets_once_on_release_and_escape_puts_it_back() {
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    let was = showing(&rt.state, "windows.gaps_in").as_f64().unwrap();
    let (x, y) = rt.find("windows.gaps_in-slider").unwrap();
    let drag = |rt: &mut Runtime<AppState>| {
        rt.pointer_down(x, y);
        rt.pointer_move(x + 40.0, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.hand.drag.as_ref().unwrap().1 > was && rt.state.feed.requests().is_empty());
    };
    drag(&mut rt);
    key(&mut rt, Key::Escape);
    rt.pointer_up(x + 40.0, y);
    settle(&mut rt);
    assert!(rt.state.hand.drag.is_none() && rt.state.feed.requests().is_empty());

    drag(&mut rt);
    rt.pointer_up(x + 40.0, y);
    settle(&mut rt);
    let set = asked(&rt);
    assert_eq!((&set["op"], &set["key"]), (&json!("metrics.set"), &json!("windows.gaps_in")));
    assert!(set["value"].as_f64().unwrap() > was);
}

/// What goes below and above zero is filled from there, and what doesn't from the start.
#[test]
fn a_slider_is_filled_from_zero() {
    let parts = |metric: &str, hub: Hub, value: f64| {
        let mut s = machine(hub);
        s.feed.put(metric, reading(State::Ok, [(String::new(), value)]));
        let rt = app(s, (1040.0, 1600.0));
        let slider = format!("/{metric}-slider/");
        let part = move |rt: &Runtime<AppState>, name: &str| {
            let end = format!("{slider}{name}");
            rt.elements().iter().find(|e| e.path.ends_with(&end)).map(|e| (e.rect[0], e.rect[0] + e.rect[2]))
        };
        let middle = |(from, to): (f32, f32)| f32::midpoint(from, to);
        (
            part(&rt, "fill").unwrap(),
            part(&rt, "track").unwrap(),
            part(&rt, "usual").map(middle),
            part(&rt, "knob").map(middle).unwrap(),
        )
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.6;
    for value in [-0.5, 0.0, 0.5] {
        let (fill, track, zero, knob) = parts("input.sensitivity", Hub::Input, value);
        let zero = zero.expect("zero isn't marked");
        assert!(near(zero, f32::midpoint(track.0, track.1)));
        assert!(near(fill.0, zero.min(knob)) && near(fill.1, zero.max(knob)), "{value}: {fill:?} {zero} {knob}");
    }
    let (fill, track, zero, knob) = parts("windows.gaps_in", Hub::Windows, 5.0);
    assert!(zero.is_none() && near(fill.0, track.0) && near(fill.1, knob));
}

/// A slider follows each key, but a key that is held down sets it once more at the end, not with
/// every repeat.
#[test]
fn keys_move_a_slider_and_set_it_once_they_rest() {
    let metric = "windows.gaps_in";
    let (min, max, step) = range(&machine(Hub::Windows), metric);
    let open = || {
        let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
        rt.state.feed.put(metric, reading(State::Ok, [(String::new(), min + 2.0 * step)]));
        rt.invalidate();
        for _ in 0..90 {
            if !rt.elements().iter().any(|e| e.focused && e.path.ends_with("windows.gaps_in-slider")) {
                key(&mut rt, Key::Tab);
            }
        }
        rt.state.feed.requests().clear();
        rt
    };
    let sent = |rt: &mut Runtime<AppState>| -> Vec<f64> {
        let all = std::mem::take(&mut *rt.state.feed.requests());
        all.iter().filter(|a| a["key"] == metric).map(|a| a["value"].as_f64().unwrap()).collect()
    };
    let rest = |rt: &mut Runtime<AppState>| (0..30).for_each(|_| _ = rt.frame(1.0 / 60.0));

    let mut rt = open();
    key(&mut rt, Key::Right);
    assert_eq!(sent(&mut rt), [min + 3.0 * step], "the first step waits");
    rest(&mut rt);
    assert!(sent(&mut rt).is_empty(), "one step is set twice");

    for i in 0..5 {
        key(&mut rt, Key::Right);
        assert_eq!(rt.state.moved_of(metric), Some(min + (4 + i) as f64 * step));
        rt.frame(1.0 / 30.0);
    }
    assert_eq!(sent(&mut rt), [min + 4.0 * step]);
    rest(&mut rt);
    assert_eq!(sent(&mut rt), [min + 8.0 * step]);
    assert_eq!((rt.state.hand.nudged.clone(), showing(&rt.state, metric).as_f64()), (None, Some(min + 8.0 * step)));

    // Ten steps at once, and not past the end.
    let shift = |rt: &mut Runtime<AppState>, key: Key| {
        rt.key(KeyEvent { key, mods: Mods { shift: true, ..Mods::default() } });
        rest(rt);
        rest(rt);
    };
    shift(&mut rt, Key::Right);
    assert_eq!(sent(&mut rt), [min + 18.0 * step]);
    shift(&mut rt, Key::Down);
    assert_eq!(sent(&mut rt), [min + 8.0 * step]);
    shift(&mut rt, Key::Left);
    assert_eq!(sent(&mut rt), [min]);

    key(&mut rt, Key::End);
    key(&mut rt, Key::Home);
    rest(&mut rt);
    assert_eq!(sent(&mut rt), [max, min]);
    key(&mut rt, Key::Home);
    assert!(sent(&mut rt).is_empty(), "it is there already");

    // Leaving the page sets it at once, rather than never.
    let mut rt = open();
    (0..3).for_each(|_| key(&mut rt, Key::Right));
    press(&mut rt, "nav-home");
    assert_eq!(sent(&mut rt), [min + 3.0 * step, min + 5.0 * step]);
}

/// The window draws for as long as anything moves, and levels move with every reading. So they do
/// it quickly, and not for a step that nobody sees.
#[test]
fn levels_come_to_rest_soon() {
    let mut s = machine(Hub::Monitor);
    // Charts that are being read pulse.
    for chart in charts_of(&s) {
        s.feed.put_history(&chart, Err("none"));
    }
    let mut rt = app(s, (1040.0, 720.0));
    settle(&mut rt);
    let mut frames = |metric: &str, values: Vec<(String, f64)>| {
        rt.state.feed.put(metric, reading(State::Ok, values));
        rt.invalidate();
        (0..60).take_while(|_| rt.frame(1.0 / 60.0)).count()
    };
    let threads = |by: f64| (0..32).map(|i| (i.to_string(), 5.0 + by * f64::from(i % 2))).collect();
    frames("cpu.thread.usage", threads(0.0));
    frames("memory.usage", vec![(String::new(), 25.0)]);
    let moved = frames("cpu.thread.usage", threads(40.0));
    assert!((4..=20).contains(&moved), "the bars take {moved} frames");
    let moved = frames("memory.usage", vec![(String::new(), 60.0)]);
    assert!((4..=20).contains(&moved), "the meters take {moved} frames");
    assert_eq!(frames("memory.usage", vec![(String::new(), 60.1)]), 0, "for a tenth of a percent");
}

/// A setting that does nothing as others are says so, and can't be moved until it does something.
#[test]
fn a_setting_without_effect_waits() {
    let flag = |s: &mut AppState, metric, on| s.feed.put(metric, value(on));
    let side = |s: &mut AppState, at: &str| {
        let was = s.feed.reading("bar.position").clone();
        s.feed.put("bar.position", Reading { values: [(String::new(), json!(at))].into(), ..was });
    };
    type Turn = Box<dyn Fn(&mut AppState, bool)>;
    let cases: [(Hub, &str, Turn); 7] = [
        (Hub::Idle, "idle.screensaver", Box::new(move |s, on| flag(s, "idle.screensaver_enabled", on))),
        (Hub::Windows, "windows.blur_size", Box::new(move |s, on| flag(s, "windows.blur", on))),
        (Hub::Windows, "windows.gaps_in", Box::new(move |s, on| flag(s, "windows.no_gaps", !on))),
        (Hub::Windows, "windows.gaps_out", Box::new(move |s, on| flag(s, "windows.no_gaps", !on))),
        (Hub::Windows, "windows.border", Box::new(move |s, on| flag(s, "windows.no_gaps", !on))),
        (Hub::Bar, "bar.height", Box::new(move |s, on| side(s, if on { "top" } else { "left" }))),
        (Hub::Bar, "bar.width", Box::new(move |s, on| side(s, if on { "right" } else { "bottom" }))),
    ];
    for (hub, metric, turn) in cases {
        let mut rt = app(machine(hub), (1040.0, 2000.0));
        let slider = format!("{metric}-slider");
        let mut heights = Vec::new();
        for on in [false, true] {
            turn(&mut rt.state, on);
            settle(&mut rt);
            let all = rt.elements();
            let element = all.iter().find(|e| e.path.ends_with(&slider)).unwrap();
            assert_eq!(element.focusable, on, "{metric:?}");
            let row = all.iter().find(|e| e.key.as_deref() == Some(metric)).unwrap();
            heights.push(row.rect[3]);
            let [x, y, w, h] = element.rect;
            rt.pointer_down(x + w - 2.0, y + h / 2.0);
            rt.frame(1.0 / 60.0);
            rt.pointer_up(x + w - 2.0, y + h / 2.0);
            settle(&mut rt);
            assert_eq!(rt.state.feed.requests().is_empty(), !on, "{metric:?}, on {on}");
        }
        assert_eq!(heights[0], heights[1], "{metric:?} changes its height");
    }
}

/// A held key would leave a gliding knob behind.
#[test]
fn a_slider_is_where_the_key_took_it() {
    let mut rt = app(machine(Hub::Input), (1040.0, 900.0));
    let knob = |rt: &Runtime<AppState>| rect_of(rt, "input.sensitivity-slider/knob")[0];
    let slider = "input.sensitivity-slider";
    let (x, y) = rt.find(slider).unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    for way in [Key::Right, Key::Home, Key::End] {
        let before = knob(&rt);
        rt.key(KeyEvent { key: way, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        let now = knob(&rt);
        settle(&mut rt);
        assert!(knob(&rt) != before && (now - knob(&rt)).abs() < 0.1, "at {now}, on the way to {}", knob(&rt));
    }
}

/// The sliders of times have as much room for a minute more as for an hour more.
#[test]
fn times_are_easy_to_hit() {
    let mut s = machine(Hub::Idle);
    s.feed.put("idle.lock", value(300.0));
    let mut rt = app(s, (1040.0, 900.0));
    let set = |rt: &mut Runtime<AppState>| asked(rt)["value"].as_f64().unwrap();
    let [x, y, w, h] = rect_of(&rt, "idle.lock-slider");
    let click = |rt: &mut Runtime<AppState>, part: f32| {
        let at = (x + 8.0 + part * (w - 16.0), y + h / 2.0);
        rt.state.feed.requests().clear();
        rt.pointer_down(at.0, at.1);
        rt.pointer_up(at.0, at.1);
        settle(rt);
        set(rt)
    };
    assert_eq!(click(&mut rt, 0.5), 240.0);
    // The knob comes to where it was put, and the next click beside it is another time.
    let knob = rect_of(&rt, "idle.lock-slider/knob");
    assert!((knob[0] + knob[2] / 2.0 - (x + w / 2.0)).abs() < 1.0, "{knob:?}");
    assert_eq!(click(&mut rt, 0.5 + 1.0 / 14.0), 300.0);
    assert_eq!(click(&mut rt, 0.5 + 2.0 / 14.0), 600.0);

    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("idle.lock-slider"));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    key(&mut rt, Key::Right);
    assert_eq!(set(&mut rt), 900.0);
}

/// At its lowest value nothing of a slider is filled, not even under the knob, whose soft edge would show it.
#[test]
fn a_slider_at_its_lowest_is_empty() {
    let filled = |volume: f64| {
        let mut s = machine(Hub::Sound);
        s.feed.put("audio.volume", value(volume));
        rect_of(&app(s, (1040.0, 1200.0)), "audio.volume-slider/fill")[2]
    };
    assert_eq!(filled(0.0), 0.0);
    assert!(filled(1.0) > 8.0, "{}", filled(1.0));
}

/// A slider for what has no effect now is gray, also to be moved for later, and has its color while
/// it is moved.
#[test]
fn a_slider_without_effect_is_gray() {
    let fill = |rt: &Runtime<AppState>, name: &str| {
        let end = format!("{name}-slider/fill");
        rt.elements().into_iter().find(|e| e.path.ends_with(&end)).unwrap_or_else(|| panic!("no {end}")).fill
    };
    let open = |hub: Hub, switch: &str, on: bool| {
        let mut s = machine(hub);
        s.feed.put(switch, value(on));
        s.feed.put("audio.volume", value(40.0));
        app(s, (1040.0, 1200.0))
    };
    let on = open(Hub::Sound, "audio.muted", false);
    let mut muted = open(Hub::Sound, "audio.muted", true);
    let (blue, gray) = (fill(&on, "audio.volume"), fill(&muted, "audio.volume"));
    assert_ne!(blue, gray);
    assert_eq!(fill(&muted, "audio.microphone_volume"), blue, "only the speakers are muted");
    // What shows around the knob under the pointer goes with it.
    let halo = |rt: &Runtime<AppState>, name: &str| {
        let end = format!("{name}-slider/halo");
        rt.elements().into_iter().find(|e| e.path.ends_with(&end)).unwrap_or_else(|| panic!("no {end}")).fill
    };
    assert_ne!(halo(&on, "audio.volume"), halo(&muted, "audio.volume"));
    assert_eq!(halo(&on, "audio.volume"), halo(&muted, "audio.microphone_volume"));
    let told = |rt: &Runtime<AppState>, name: &str| {
        let (node, _) = spoken(rt).into_iter().find(|(n, _)| n["role"] == "slider" && n["name"] == name).unwrap();
        node["description"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!((told(&on, "Volume").as_str(), told(&muted, "Volume").as_str()), ("", "Muted."));

    let [x, y, w, h] = rect_of(&muted, "audio.volume-slider");
    muted.state.feed.requests().clear();
    muted.pointer_down(x + w * 0.7, y + h / 2.0);
    settle(&mut muted);
    assert_eq!(fill(&muted, "audio.volume"), blue);
    muted.pointer_up(x + w * 0.7, y + h / 2.0);
    settle(&mut muted);
    assert_eq!(fill(&muted, "audio.volume"), gray);
    assert_eq!(asked(&muted)["key"], "audio.volume");

    let (idle, awake) = (open(Hub::Idle, "idle.stay_awake", false), open(Hub::Idle, "idle.stay_awake", true));
    assert_eq!((fill(&idle, "idle.lock"), fill(&awake, "idle.lock")), (blue, gray));
}

/// The value beside a slider can be pressed to type one, also one between its stops.
#[test]
fn a_value_can_be_typed() {
    let mut s = machine(Hub::Idle);
    s.feed.put("idle.stay_awake", value(false));
    s.feed.put("idle.lock", value(300.0));
    let mut rt = app(s, (1040.0, 1200.0));
    rt.state.feed.requests().clear();

    press(&mut rt, "idle.lock type");
    assert!(
        says(&rt, "Type a time up to 1 h, or 0 for never.") && rt.state.typed("dialog-value") == "5 min",
        "{:?}",
        texts(&rt)
    );
    // What it has is selected, so typing replaces it.
    write(&mut rt, "2 h");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(says(&rt, "The longest time is 1 h.") && rt.state.overlay.is_some() && rt.state.feed.requests().is_empty());
    for _ in 0..3 {
        key(&mut rt, Key::Backspace);
    }
    write(&mut rt, "7");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    let set = asked(&rt);
    assert_eq!((&set["key"], &set["value"]), (&json!("idle.lock"), &json!(420.0)));

    // From the keyboard, on the slider itself. Leaving it as it is does nothing.
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    rt.state.feed.requests().clear();
    for _ in 0..90 {
        if !rt.elements().iter().any(|e| e.focused && e.path.ends_with("windows.gaps_in-slider")) {
            key(&mut rt, Key::Tab);
        }
    }
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(says(&rt, "Type a value from 0 px to 40 px."));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.feed.requests().is_empty());
}

/// Where a value is typed, the default is named and can be taken with one press, whatever was typed. It is
/// offered only while the value is another, and only for what has a default.
#[test]
fn a_typed_value_can_be_the_default() {
    let open = |hub: Hub, metric: &str, now: f64, size: f64, window: (f32, f32)| {
        let mut s = machine(hub);
        s.feed.put(metric, value(now));
        text_size(&mut s, size);
        let mut rt = app(s, window);
        press(&mut rt, &format!("{metric} type"));
        settle(&mut rt);
        rt
    };
    for (window, size) in [((1040.0, 1200.0), 12.0), ((560.0, 1200.0), 12.0), ((560.0, 1200.0), 20.0)] {
        let mut rt = open(Hub::Tweaks, "tweaks.file_watches", 65_536.0, size, window);
        let range = "Type a value from 65,536 to 2,097,152. The default is 524,288.";
        assert!(texts(&rt).iter().any(|t| plain(t) == range), "{:?}", texts(&rt));
        let (dialog, reset) = (rect_of(&rt, "/dialog"), rect_of(&rt, "/dialog-reset"));
        let (cancel, set) = (rect_of(&rt, "/dialog-cancel"), rect_of(&rt, "/dialog-accept"));
        let title = rect_of(&rt, "/about/title");
        assert!((reset[0] + 8.0 - title[0]).abs() < 0.6, "{reset:?} isn't in line with {title:?}");
        assert!(reset[0] >= dialog[0] && reset[0] + reset[2] <= cancel[0], "{reset:?} is over {cancel:?}");
        assert!(set[0] + set[2] <= dialog[0] + dialog[2], "{set:?} leaves {dialog:?}");
        write(&mut rt, "nonsense");
        press(&mut rt, "dialog-reset");
        settle(&mut rt);
        let set = asked(&rt);
        assert_eq!((&set["key"], &set["value"]), (&json!("tweaks.file_watches"), &json!(524_288.0)));
    }
    let rt = open(Hub::Tweaks, "tweaks.swappiness", 60.0, 12.0, (1040.0, 1200.0));
    assert!(rt.find("dialog-reset").is_none(), "it is the default already");
    let rt = open(Hub::Windows, "windows.gaps_in", 7.0, 12.0, (1040.0, 1200.0));
    assert!(rt.find("dialog-reset").is_none(), "nobody knows its default");
}

/// Omarchy limits what waits for the disk to a number of bytes. The kernel then says 0 for the share
/// of memory, which is no limit of nothing.
#[test]
fn a_fixed_size_is_not_no_share() {
    let mut s = machine(Hub::Tweaks);
    let fixed = "Currently a fixed size. Changing this sets a percentage of memory.";
    s.feed.put("tweaks.dirty_ratio", value(0.0));
    let mut rt = app(s, (1040.0, 1200.0));
    let count = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().filter(|t| *t == what).count();
    assert_eq!((count(&rt, "Fixed"), count(&rt, fixed), count(&rt, "0%")), (1, 1, 0));
    // It can still be made a share, by typing one too.
    press(&mut rt, "tweaks.dirty_ratio type");
    write(&mut rt, "15");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&rt)["value"], json!(15.0));

    // So the list of changes says, too.
    let mut s = machine(Hub::Changes);
    let change = json!({"id": "1", "at": 1000.0, "name": "tweaks.dirty_ratio", "was": "0", "now": "15", "undo": true});
    let table = json!({"state": "ok", "at": 1, "rows": [change]});
    s.feed.put("atmos.changes", serde_json::from_value(table).unwrap());
    let rt = app(s, (1040.0, 1200.0));
    assert_eq!(count(&rt, "Fixed → 15%"), 1);
}

/// A slider marks what is usual where the page names it, and nowhere else. The knob goes there from nearby.
#[test]
fn a_slider_marks_and_catches_what_is_usual() {
    // Where each slider is that has such a value.
    let mut marked = Vec::new();
    for &hub in Hub::ALL {
        let s = machine(hub);
        for item in s.feed.page().unwrap().items() {
            if let Some(usual) = item.slide.as_ref().and_then(|slide| slide.scale.usual) {
                marked.push((hub, item.key.clone(), usual));
            }
        }
    }
    assert!(marked.len() > 3, "{marked:?}");
    for (hub, metric, usual) in &marked {
        let (metric, usual) = (metric.as_str(), *usual);
        let mut s = machine(*hub);
        let (min, max, step) = range(&s, metric);
        s.feed.put(metric, reading(State::Ok, [(String::new(), if usual - min < max - usual { max } else { min })]));
        let mut rt = app(s, (1040.0, 1600.0));
        let slider = format!("/{metric}-slider");
        let [x, _, w, _] = rect_of(&rt, &format!("{slider}/usual"));
        let [_, y, _, h] = rect_of(&rt, &slider);
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        // How far apart two values are on the bar, which is a knob wider than the way of the knob.
        let [_, _, bar, _] = rect_of(&rt, &format!("{slider}/track"));
        let apart = (step / (max - min)) as f32 * (bar - 16.0);
        for side in [-1.0, 1.0] {
            let off = side * apart.min(4.0) * 0.9;
            rt.pointer_down(x + off, y);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.moved_of(metric), Some(usual), "{metric:?} {off}");
            // The values beside it can be chosen, too.
            rt.pointer_move(x + side * apart * 1.25, y);
            rt.frame(1.0 / 60.0);
            let beside = rt.state.moved_of(metric).unwrap();
            assert!((beside - usual - f64::from(side) * step).abs() < 1e-6, "{metric:?}: {beside} beside {usual}");
            key(&mut rt, Key::Escape);
            rt.pointer_up(x, y);
            settle(&mut rt);
        }
    }
}

/// Set elsewhere, a value can be past the end of its slider. More of it must not make it less.
#[test]
fn more_of_what_is_past_the_end_is_not_less() {
    for (metric, hub) in [
        ("audio.volume", Hub::Sound),
        ("windows.gaps_in", Hub::Windows),
        // Of those with their own stops.
        ("idle.lock", Hub::Idle),
    ] {
        let most = range(&machine(hub), metric).1;
        let past = most * 1.25;
        let open = || {
            let mut s = machine(hub);
            s.feed.put(metric, reading(State::Ok, [(String::new(), past)]));
            app(s, (1040.0, 1600.0))
        };
        let slider = format!("{metric}-slider");
        for (pressed, want) in [(Key::Right, None), (Key::End, None), (Key::PageUp, None), (Key::Left, Some(()))] {
            let mut rt = open();
            for _ in 0..90 {
                if !rt.elements().iter().any(|e| e.focused && e.path.ends_with(&slider)) {
                    key(&mut rt, Key::Tab);
                }
            }
            key(&mut rt, pressed.clone());
            let now = rt.state.moved_of(metric);
            assert_eq!(now.map(|_| ()), want, "{metric:?} {pressed:?}: {now:?}");
            assert!(now.is_none_or(|now| now <= most));
        }
        // A knob that is taken and hardly moved stays, too, and goes back from there.
        let mut rt = open();
        let [x, y, w, h] = rect_of(&rt, &format!("/{slider}/knob"));
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        rt.pointer_down(x, y);
        rt.pointer_move(x + 6.0, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.moved_of(metric), Some(past), "{metric:?}");
        rt.pointer_up(x + 6.0, y);
        settle(&mut rt);
        assert!(rt.state.feed.requests().iter().all(|a| a["key"] != metric));
        rt.pointer_down(x, y);
        rt.pointer_move(x - 60.0, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.moved_of(metric).unwrap() < most, "{metric:?}");
    }
}

/// Nothing moves or is cut off while a slider is moved.
#[test]
fn a_slider_has_room_for_all_it_says() {
    /// How wide a character of a value is.
    const LETTER: f32 = 7.3;
    let mut s = machine(Hub::Home);
    let mut sliders = 0;
    for &hub in Hub::ALL {
        s.open(hub);
        s.feed.catch_up();
        for slide in s.feed.page().unwrap().items().filter_map(|item| item.slide.as_ref()) {
            let (scale, room) = (&slide.scale, atmos::ui::kit::said_width(&slide.scale));
            let steps = ((scale.max - scale.min) / scale.step).round() as usize;
            for i in 0..=steps {
                let said = slide.says(Some(scale.min + i as f64 * scale.step));
                assert!(said.chars().count() as f32 * LETTER <= room, "{}: {said}", slide.does.key);
            }
            sliders += 1;
        }
    }
    assert!(sliders > 20, "{sliders}");
}

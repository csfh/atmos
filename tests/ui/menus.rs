//! Pickers and their menus, and choices side by side.

use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use super::{
    RED, app, asked, key, machine, press, reading, rect_of, settle, single, spoken, text_size, texts,
    with_another_display, write,
};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};

#[test]
fn a_menu_opens_is_searched_and_chooses() {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    zones.values = [(String::new(), Value::Text("Zone/3".into()))].into();
    s.metrics.put(Metric::SystemTimezone, zones);
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    assert!(matches!(&rt.state.overlay, Some(Overlay::Menu(key)) if key == "system.timezone"));
    write(&mut rt, "zone 27");
    assert!(rt.find("option-Zone∕3").is_none());
    press(&mut rt, "option-Zone∕27");
    assert!(rt.state.overlay.is_none());
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "system.timezone", "value": "Zone/27"}));

    press(&mut rt, "system.timezone-trigger");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());
}

/// Tab comes to what is chosen, not to what is first. Arrows look through the themes without
/// applying any.
#[test]
fn choices_are_entered_at_the_chosen_one() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    let focused =
        |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
    press(&mut rt, "accent-green");
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    asked(&mut rt);
    press(&mut rt, "nav-appearance");
    let mut stops = Vec::new();
    for _ in 0..80 {
        key(&mut rt, Key::Tab);
        let at = focused(&rt);
        stops.push(at.rsplit('/').next().unwrap_or_default().to_string());
        if at.ends_with("/theme-tokyo-night") {
            key(&mut rt, Key::Right);
            assert!(focused(&rt).ends_with("/theme-catppuccin-latte"));
            assert!(rt.state.metrics.unsent.iter().all(|sent| sent["key"] != "appearance.theme"), "it was applied");
            key(&mut rt, Key::Left);
        }
    }
    let at = |start: &str| {
        let mut all: Vec<_> = stops.iter().filter(|stop| stop.starts_with(start)).cloned().collect();
        all.dedup();
        all
    };
    assert_eq!(at("theme-"), ["theme-tokyo-night"], "{stops:?}");
    assert_eq!(at("accent-"), ["accent-green"], "{stops:?}");
}

/// So do the options of a menu that is searched.
#[test]
fn a_menu_shows_what_was_found() {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    s.metrics.put(Metric::SystemTimezone, zones);
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    settle(&mut rt);
    let colors = |rt: &Runtime<AppState>, name: &str| {
        let all = rt.elements();
        let of = all.iter().find(|e| e.path.contains("/listbox") && e.text.as_deref() == Some(name));
        let [x, y, w, h] = of.unwrap_or_else(|| panic!("no {name}")).rect;
        let within = |r: &[f32; 4]| r[0] >= x - 1.0 && r[0] < x + w && r[1] >= y - 1.0 && r[1] + r[3] <= y + h + 1.0;
        let mut all: Vec<_> =
            rt.instances.iter().filter(|i| within(&i.rect)).map(|i| i.fill.map(f32::to_bits)).collect();
        all.sort();
        all.dedup();
        all.len()
    };
    assert_eq!(colors(&rt, "Zone 3"), 1);
    // From the start of a word, and in the middle of one.
    write(&mut rt, "9");
    settle(&mut rt);
    assert_eq!((colors(&rt, "Zone 9"), colors(&rt, "Zone 19")), (2, 2));
}

/// With no room below, a menu opens above and stays there while its options are searched.
#[test]
fn a_menu_keeps_its_side() {
    let state = || {
        let mut s = machine(Hub::System);
        let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
        zones.options =
            (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
        s.metrics.put(Metric::SystemTimezone, zones);
        s
    };
    let place = |rt: &Runtime<AppState>, end: &str| {
        rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
    };
    let low = place(&app(state(), (1040.0, 1400.0)), "system.timezone-trigger")[1];
    // The lower window has room below for what the search leaves, but not for all options.
    for (height, up) in [(1400.0, false), (low + 170.0, true)] {
        let mut rt = app(state(), (1040.0, height));
        press(&mut rt, "system.timezone-trigger");
        let mut at = None;
        for query in ["", "zone 27", "mars"] {
            write(&mut rt, query);
            let ([_, y, _, h], [_, top, _, tall]) =
                (place(&rt, "system.timezone-trigger"), place(&rt, "system.timezone-menu"));
            let gap = if up { y - (top + tall) } else { top - (y + h) };
            assert!((gap - 4.0).abs() < 0.6, "{height} {query:?}: trigger at {y}, menu {top} to {}", top + tall);
            // The field that is typed in stays where it is.
            let field = place(&rt, "/menu-find-box")[1];
            assert!((*at.get_or_insert(field) - field).abs() < 0.6, "{height} {query:?}: the field moves to {field}");
        }
    }
}

/// A long menu is worked from its search field: it opens at the choice of now, and the arrows and
/// the pointer move one highlight, which Enter chooses.
#[test]
fn a_searched_menu_is_worked_from_the_keyboard() {
    let open = || {
        let mut s = machine(Hub::System);
        let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
        zones.options =
            (0..400).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
        zones.values = [(String::new(), Value::Text("Zone/303".into()))].into();
        s.metrics.put(Metric::SystemTimezone, zones);
        let mut rt = app(s, (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        rt
    };
    let typing = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("/menu-find"));
    let in_view = |rt: &Runtime<AppState>, option: &str| {
        let all = rt.elements();
        let rect = |end: &str| all.iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
        let [_, top, _, tall] = rect("/listbox").unwrap();
        rect(&format!("/{option}")).is_some_and(|[_, y, _, h]| y >= top && y + h <= top + tall)
    };
    let chosen = |value: &str| json!({"op": "metrics.set", "key": "system.timezone", "value": value});

    // It opens at the choice of now, builds little more than what is in view, and Enter keeps it.
    let mut rt = open();
    assert!(in_view(&rt, "option-Zone∕303") && typing(&rt));
    let built = rt.elements().iter().filter(|e| e.role == "option").count();
    assert!((8..100).contains(&built), "{built} options are built");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "Enter changed the time zone");

    // How far down it is shows at its edge, where the list is dragged. The keyboard stays in the search.
    let mut rt = open();
    let bar = |rt: &Runtime<AppState>| {
        let all = rt.elements().into_iter().filter(|e| e.path.contains("system.timezone-options-area"));
        all.filter(|e| e.key.as_deref() == Some("thumb")).map(|e| e.rect).next_back().unwrap()
    };
    let ([x, y, w, h], listed) = (bar(&rt), rect_of(&rt, "/listbox"));
    assert!(x + w <= listed[0] + listed[2] && y > listed[1] + listed[3] / 2.0, "{:?} of {listed:?}", bar(&rt));
    let (x, y) = (x + w - 2.0, y + h / 2.0);
    rt.pointer_move(x, y);
    settle(&mut rt);
    rt.pointer_down(x, y);
    rt.pointer_move(x, listed[1]);
    rt.pointer_up(x, listed[1]);
    settle(&mut rt);
    assert!(in_view(&rt, "option-Zone∕0") && typing(&rt) && rt.state.overlay.is_some());

    // The arrows move from there, and what they reach comes into view.
    let mut rt = open();
    key(&mut rt, Key::Up);
    (0..3).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert!(in_view(&rt, "option-Zone∕329") && typing(&rt));
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/329"));

    // Options that scroll by under a pointer at rest don't take the highlight.
    let mut rt = open();
    let (x, y) = rt.find("option-Zone∕304").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.pointed.as_deref(), Some("Zone/304"));
    (0..3).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert_eq!(rt.state.pointed.as_deref(), Some("Zone/331"));

    // A search starts over at its first match, and stops at its last.
    let mut rt = open();
    write(&mut rt, "zone 27");
    assert!(in_view(&rt, "option-Zone∕27"));
    (0..40).for_each(|_| key(&mut rt, Key::Down));
    settle(&mut rt);
    assert!(in_view(&rt, "option-Zone∕279"));
    (0..40).for_each(|_| key(&mut rt, Key::Up));
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/27"));

    // The pointer moves the same highlight, and the keyboard stays in the field.
    let mut rt = open();
    let (x, y) = rt.find("option-Zone∕305").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.pointed.as_deref(), Some("Zone/305"));
    assert!(typing(&rt), "the pointer took the keyboard from the field");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/306"));
}

const LONG: &str = "Family 17h/19h HD Audio Controller Analog Stereo and Digital Surround 5.1 (IEC958)";

/// A state whose time zone has these options, the chosen one among them.
fn choices(labels: &[String], now: &str) -> AppState {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = labels.iter().map(|l| atmos::metrics::Offered::new(l.as_str(), l.as_str())).collect();
    zones.values = [(String::new(), Value::Text(now.into()))].into();
    s.metrics.put(Metric::SystemTimezone, zones);
    s
}

/// A short menu has no search field: letters lead to an option, and so do the keys for the ends.
#[test]
fn a_short_menu_is_worked_from_the_keyboard() {
    let names: Vec<_> = ["Alpha", "Beta", "Bravo", "Charlie", "Delta"].map(String::from).into();
    let last = Key::Text("d".into());
    for (keys, want) in [
        (vec![last], "Delta"),
        (vec![Key::Text("b".into())], "Beta"),
        (vec![Key::Text("b".into()), Key::Text("r".into())], "Bravo"),
        (vec![Key::Home], "Alpha"),
        (vec![Key::End], "Delta"),
        (vec![Key::PageUp], "Alpha"),
        (vec![Key::PageDown], "Delta"),
        (vec![Key::Down], "Delta"),
        (vec![Key::Up, Key::Up], "Beta"),
    ] {
        let mut rt = app(choices(&names, "Charlie"), (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        keys.iter().for_each(|to| key(&mut rt, to.clone()));
        settle(&mut rt);
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none(), "{keys:?} choose nothing");
        assert_eq!(asked(&mut rt)["value"], want, "{keys:?}");
    }
}

/// The keys for the ends lead to the first and the last option of a searched menu, and words are
/// found in any order.
#[test]
fn a_searched_menu_has_ends_and_finds_words() {
    let mut names: Vec<_> = (0..40).map(|i| format!("Zone {i}")).collect();
    names[20] = "Europe/Copenhagen".into();
    let open = || {
        let mut rt = app(choices(&names, "Zone 5"), (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        rt
    };
    for (to, want) in [(Key::End, "Zone 39"), (Key::Home, "Zone 0")] {
        let mut rt = open();
        key(&mut rt, to);
        settle(&mut rt);
        let ([_, top, _, tall], [_, y, _, h]) = (rect_of(&rt, "/listbox"), rect_of(&rt, &format!("/option-{want}")));
        assert!(y >= top && y + h <= top + tall, "{want} is out of view");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt)["value"], want);
    }
    let mut rt = open();
    write(&mut rt, "copen  eur");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], "Europe/Copenhagen");
    // With a slip of the finger, too.
    let mut rt = open();
    write(&mut rt, "copenahgen");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], "Europe/Copenhagen");
    // Nothing found: it says so, and Enter chooses nothing.
    let mut rt = open();
    write(&mut rt, "mars");
    assert!(texts(&rt).contains(&"Nothing matches “mars”".into()));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_some() && rt.state.metrics.unsent.is_empty());
}

/// Long names can be read whole: short menus wrap them, and searched ones tell the highlighted
/// one beside the menu, for the pointer and the keyboard alike.
#[test]
fn long_options_can_be_read_whole() {
    let tip = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let what = all.iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text.clone());
        what.map(|what| (what, all.iter().find(|e| e.path.ends_with("/tip")).unwrap().rect))
    };
    for (w, size) in [(1040.0, 12.0), (560.0, 12.0), (1040.0, 19.0)] {
        // A short menu.
        let mut s = choices(&["One".into(), LONG.into(), "Three".into()], "One");
        text_size(&mut s, size);
        let mut rt = app(s, (w, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        let menu = rect_of(&rt, "system.timezone-menu");
        assert!(menu[0] >= 0.0 && menu[0] + menu[2] <= w, "{menu:?} leaves a window {w} wide");
        let of = |name: &str| rect_of(&rt, &format!("option-{name}"));
        let (one, long, three) = (of("One"), of(&LONG.replace('/', "∕")), of("Three"));
        assert!(long[3] > one[3] * 1.4, "the long name is cut off: {long:?} and {one:?}");
        assert!(long[1] >= one[1] + one[3] && three[1] >= long[1] + long[3]);

        let mut names: Vec<_> = (0..40).map(|i| format!("Zone {i}")).collect();
        names[2] = LONG.into();
        let open = || {
            let mut s = choices(&names, "Zone 1");
            text_size(&mut s, size);
            let mut rt = app(s, (w, 1200.0));
            press(&mut rt, "system.timezone-trigger");
            rt
        };
        let mut rt = open();
        assert_eq!(tip(&rt), None, "nothing is cut off yet");
        key(&mut rt, Key::Down);
        settle(&mut rt);
        let (what, [x, y, tw, th]) = tip(&rt).expect("the keyboard tells nothing");
        assert_eq!(what, LONG);
        assert!(x >= 0.0 && x + tw <= w);
        let words = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).unwrap().rect;
        assert!(words[2] <= tw && words[3] <= th, "the words {words:?} leave their box, {tw} by {th}");
        let find = rect_of(&rt, "/menu-find-box");
        let menu = rect_of(&rt, "system.timezone-menu");
        let beside = x + tw <= menu[0] || x >= menu[0] + menu[2];
        assert!(beside || y >= find[1] + find[3] || y + th <= find[1], "it covers the search field");
        assert!(beside || w < 1000.0 || size > 12.0, "there is room beside the menu");
        key(&mut rt, Key::Down);
        settle(&mut rt);
        assert_eq!(tip(&rt), None, "it stays for an option that isn't cut off");

        let mut rt = open();
        let (x, y) = rt.find(&format!("option-{}", LONG.replace('/', "∕"))).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(tip(&rt).map(|(what, _)| what).as_deref(), Some(LONG));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!((tip(&rt), asked(&mut rt)["value"].as_str()), (None, Some(LONG)));
    }
}

/// The choices of a control stand apart as far as they are from its edge, and the thumb is on the chosen one.
#[test]
fn choices_side_by_side_do_not_touch() {
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    let of = |rt: &Runtime<AppState>, value: &str| rect_of(rt, &format!("/bar.position-{value}"));
    let (all, options) = (rect_of(&rt, "/bar.position-options"), rt.state.options(Metric::BarPosition));
    let names: Vec<_> = options.iter().map(|o| o.value.clone()).collect();
    let rects: Vec<_> = names.iter().map(|name| of(&rt, name)).collect();
    assert!(rects.len() > 1);
    assert_eq!(rects[0][0] - all[0], 2.0);
    for pair in rects.windows(2) {
        assert_eq!(pair[1][0] - pair[0][0] - pair[0][2], 2.0);
    }
    let last = rects.last().unwrap();
    assert_eq!(all[0] + all[2] - last[0] - last[2], 2.0);
    for (name, rect) in names.iter().zip(&rects) {
        rt.state.metrics.put(
            Metric::BarPosition,
            Reading { options: options.clone(), ..single(State::Ok, Value::Text(name.clone())) },
        );
        rt.invalidate();
        settle(&mut rt);
        let thumb = rt
            .elements()
            .iter()
            .find(|e| e.path.contains("/bar.position-options") && e.path.ends_with("/thumb"))
            .unwrap()
            .rect;
        assert!((thumb[0] - rect[0]).abs() < 0.6 && (thumb[2] - rect[2]).abs() < 0.6, "{name}: {thumb:?} and {rect:?}");
    }
}

/// The pickers of a list are below each other, and so are the switches, though only some can be flipped.
#[test]
fn the_pickers_of_workspaces_line_up() {
    for width in [560.0, 1040.0] {
        let rt = app(with_another_display(), (width, 2000.0));
        let all = rt.elements();
        let ends = |what: &str| {
            let of = all
                .iter()
                .filter(|e| e.key.as_deref().is_some_and(|k| k.contains("workspaces.rules") && k.ends_with(what)));
            of.map(|e| e.rect[0] + e.rect[2]).collect::<Vec<_>>()
        };
        let pickers = ends("-trigger");
        assert!(pickers.len() >= 10 && !ends(" switch").is_empty(), "{pickers:?}");
        assert!(pickers.iter().all(|end| (end - pickers[0]).abs() < 0.5), "{pickers:?}");
        let switches = ends(" switch");
        assert_eq!(switches.len(), pickers.len());
        assert!(switches.iter().all(|end| (end - switches[0]).abs() < 0.5), "{switches:?}");
    }
}

/// A workspace can be kept open once it has a display. Until then its switch does nothing, and says why.
#[test]
fn a_switch_says_what_it_needs_first() {
    let mut rt = app(with_another_display(), (1040.0, 2000.0));
    // Also where nobody points at the switch, and only where it is so.
    let says = |rt: &Runtime<AppState>, words: &str| texts(rt).iter().any(|text| text.starts_with(words));
    let one = app(machine(Hub::Workspaces), (1040.0, 2000.0));
    let (several, single) = ("Choose a display for a workspace", "A workspace that is kept open");
    assert!(says(&rt, several) && !says(&rt, single), "{:?}", texts(&rt));
    assert!(says(&one, single) && !says(&one, several), "{:?}", texts(&one));
    let all = rt.elements();
    let locked = all.iter().find(|e| e.key.as_deref().is_some_and(|k| k.ends_with(" locked"))).unwrap();
    let (key, [x, y, w, h]) = (locked.key.clone().unwrap(), locked.rect);
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_move(x, y);
    settle(&mut rt);
    let told = "Choose a display first";
    assert!(texts(&rt).iter().any(|t| t == told), "{:?}", texts(&rt));
    let read_out = rt.accessibility_json().to_string();
    assert!(read_out.contains("Choose a display first"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty(), "{key}");
}

/// Of one display there is nothing to choose, so there is no picker, but for a workspace that is on another display
/// that isn't connected. What is no longer kept open has no rule left that nobody would see.
#[test]
fn one_display_has_no_pickers() {
    let mut s = machine(Hub::Workspaces);
    let rule = |workspace: &str, display: &str, persistent: bool| json!({"workspace": workspace, "display": display, "persistent": persistent, "removable": true});
    let rows = vec![rule("4", "eDP-1", true), rule("6", "DP-9", false)];
    s.metrics.put(Metric::WorkspacesRules, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 2000.0));
    rt.on_key = Some(atmos::ui::on_key);
    let keys: Vec<_> =
        rt.elements().into_iter().filter_map(|e| e.key).filter(|key| key.ends_with("-trigger")).collect();
    assert_eq!(keys, ["list workspaces.rules 6 Display-trigger"]);
    press(&mut rt, "list workspaces.rules 4 switch");
    let release = json!({"op": "actions.run", "key": "workspaces.release", "value": {"workspace": "4"}});
    assert_eq!(asked(&mut rt), release);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    let kept = json!({"workspace": "4", "display": "eDP-1", "persistent": true});
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "workspaces.assign", "value": kept}));
}

/// Of one display there is nothing to choose, so the switch takes that. Taking it back leaves the workspace
/// without one, as it was.
#[test]
fn a_workspace_is_kept_open_on_the_only_display() {
    let mut rt = app(machine(Hub::Workspaces), (1040.0, 2000.0));
    rt.on_key = Some(atmos::ui::on_key);
    assert!(!rt.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.ends_with(" locked"))));
    let run = |action: &str, value: Json| json!({"op": "actions.run", "key": action, "value": value});
    press(&mut rt, "list workspaces.rules 5 switch");
    settle(&mut rt);
    let kept = json!({"workspace": "5", "display": "eDP-1", "persistent": true});
    assert_eq!(asked(&mut rt), run("workspaces.assign", kept.clone()));
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    let undo =
        |shift| KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, shift, ..Mods::default() } };
    rt.key(undo(false));
    settle(&mut rt);
    assert_eq!(asked(&mut rt), run("workspaces.release", json!({"workspace": "5"})));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.tell(1.0);
    let said: Vec<_> = rt.state.toasts.iter().map(|t| t.text.clone()).collect();
    assert_eq!(said, ["“Keep open when empty” is off again for Workspace 5"]);
    rt.key(undo(true));
    settle(&mut rt);
    assert_eq!(asked(&mut rt), run("workspaces.assign", kept));
}

/// The control of a setting stays the same when what the machine offers for it changes.
#[test]
fn a_choice_keeps_its_control() {
    use atmos::metrics::{Kind, Offered};
    for (hub, metric) in [
        (Hub::Sound, Metric::AudioOutput),
        (Hub::Sound, Metric::AudioInput),
        (Hub::System, Metric::SystemTimezone),
        (Hub::Network, Metric::NetworkDns),
        (Hub::Appearance, Metric::AppearanceFont),
    ] {
        assert!(metric.kind() == Kind::Choice && metric.options().is_none(), "{metric:?}");
        for count in [1, 2, 4, 5, 20] {
            let mut s = machine(hub);
            let options = (0..count).map(|i| Offered::new(format!("o{i}"), format!("One {i}"))).collect();
            s.metrics.put(metric, Reading { options, ..single(State::Ok, Value::Text("o0".into())) });
            let rt = app(s, (1040.0, 2400.0));
            let menu = rt.elements().iter().any(|e| e.key.as_deref() == Some(&format!("{}-trigger", metric.name())));
            assert!(menu, "{metric:?} with {count} options is no menu");
        }
    }
    // Options that are always the same are all in view.
    let rt = app(machine(Hub::Bar), (1040.0, 2400.0));
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("bar.position-options")));
}

/// The menu of an app to open things with has the apps' icons. One without gets a plain one, also where
/// none has any. Other menus have no room for them.
#[test]
fn a_menu_of_apps_has_their_icons() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-menu-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("icon.png");
    std::fs::write(&file, RED).unwrap();
    let mut s = machine(Hub::Defaults);
    let mut browser = s.metrics.get(Metric::DefaultsBrowser).clone();
    browser.options.iter_mut().filter(|o| !o.icon.is_empty()).for_each(|o| o.icon = file.to_str().unwrap().into());
    s.metrics.put(Metric::DefaultsBrowser, browser);
    let mut rt = app(s, (1040.0, 900.0));
    let under = |rt: &Runtime<AppState>, place: &str| {
        rt.elements().iter().filter(|e| e.path.contains(place) && e.path.ends_with("/icon")).count()
    };
    assert_eq!(under(&rt, "defaults.browser-trigger"), 1);
    assert_eq!(under(&rt, "defaults.agent-trigger"), 1);

    press(&mut rt, "defaults.browser-trigger");
    settle(&mut rt);
    let glyphs = rt.elements().iter().filter(|e| e.path.contains("/option-") && e.path.ends_with("/glyph")).count();
    assert_eq!((under(&rt, "/option-"), glyphs), (2, 1), "Firefox has its own, Chromium a plain one");
    let left = |rt: &Runtime<AppState>, value: &str| rect_of(rt, &format!("option-{value} name"))[0];
    assert_eq!(left(&rt, "firefox"), left(&rt, "chromium"));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    press(&mut rt, "defaults.agent-trigger");
    settle(&mut rt);
    let options = rt.elements().iter().filter(|e| e.role == "option").count();
    assert!(options > 0);
    assert_eq!(under(&rt, "/option-"), options);

    let mut rt = app(machine(Hub::Input), (1040.0, 900.0));
    press(&mut rt, "input.caps_lock-trigger");
    settle(&mut rt);
    assert!(rt.state.overlay.is_some());
    assert_eq!(under(&rt, "/option-") + under(&rt, "input.caps_lock-trigger"), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Whatever was in use while the page is open stays in sight to go back to, and no card moves when
/// one is chosen.
#[test]
fn the_last_wallpaper_stays_in_sight() {
    fn put(s: &mut AppState, count: usize, now: usize) {
        let row = |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": i > 7});
        let rows = (0..count).map(row).collect();
        s.metrics.put(Metric::AppearanceWallpapers, Reading { rows, ..reading(State::Ok, []) });
        s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(format!("/w/{now}.jpg"))));
    }
    let mut rt = app(machine(Hub::Appearance), (1040.0, 2000.0));
    rt.poll = Some(atmos::live::poll);
    let now = |rt: &mut Runtime<AppState>, count, now| {
        put(&mut rt.state, count, now);
        rt.invalidate();
        settle(rt);
        let shown = texts(rt).into_iter().filter_map(|t| t.strip_prefix("Number ")?.parse().ok());
        shown.collect::<Vec<usize>>()
    };
    assert_eq!(now(&mut rt, 9, 8), [8, 0, 1, 2, 3, 4]);
    for chosen in [2, 4, 0, 8] {
        assert_eq!(now(&mut rt, 9, chosen), [8, 0, 1, 2, 3, 4], "{chosen}");
    }
    // One that is added comes first, and the one from before is still there, also when it was the
    // last that had room.
    assert_eq!(now(&mut rt, 9, 4), [8, 0, 1, 2, 3, 4]);
    let added = now(&mut rt, 10, 9);
    assert!(added[0] == 9 && added.len() == 6 && [4, 8].iter().all(|used| added.contains(used)), "{added:?}");
    assert_eq!(now(&mut rt, 10, 4), added);
    assert_eq!(now(&mut rt, 10, 8), added);
    // However many there were, the one in use shows.
    for used in 0..10 {
        let shown = now(&mut rt, 10, used);
        assert!(shown.len() == 6 && shown.contains(&used), "{used}: {shown:?}");
    }
    // Next time only the one in use comes first.
    rt.state.open(Hub::Sound);
    rt.invalidate();
    settle(&mut rt);
    rt.state.open(Hub::Appearance);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(now(&mut rt, 10, 9), [9, 0, 1, 2, 3, 4]);
}

/// Names in a short menu wrap, and one without spaces doesn't lie over the next.
#[test]
fn a_long_word_breaks_in_a_menu() {
    let names = ["A".repeat(120), "many words ".repeat(12), "Short".into()];
    let mut rt = app(choices(&names, "Short"), (560.0, 700.0));
    press(&mut rt, "system.timezone-trigger");
    let mut below = 0.0;
    for name in &names {
        let of = |end: &str| {
            let end = format!("/option-{name}{end}");
            rt.elements().into_iter().find(|e| e.path.ends_with(&end)).unwrap().rect
        };
        let ([_, y, _, h], [_, name_y, _, name_h]) = (of(""), of(&format!("/what/option-{name} name")));
        assert!(y >= below, "an option lies over another");
        assert!(name_y >= y && name_y + name_h <= y + h, "a name of {name_h} is in an option of {h}");
        below = y + h;
    }
}

/// A menu opens with the highlight on what is chosen, and the first arrow moves it, also when the
/// pointer has opened it.
#[test]
fn the_first_arrow_moves_in_a_menu() {
    let trigger = "list displays.connected eDP-1 Scale-trigger";
    let open = || {
        let mut rt = app(machine(Hub::Displays), (1040.0, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, trigger);
        rt
    };
    let lit = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let of = all.iter().filter(|e| e.role == "option" && e.fill.a > 0.0);
        of.map(|e| e.path.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    let at = |rt: &Runtime<AppState>| {
        rt.elements().iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap()
    };
    for (arrow, to) in [(Key::Down, "1.6"), (Key::Up, "1.33"), (Key::Text("2".into()), "2")] {
        let mut rt = open();
        assert_eq!((at(&rt), lit(&rt)), ("option-1.57".into(), vec!["option-1.57".to_string()]));
        key(&mut rt, arrow.clone());
        assert_eq!(at(&rt), format!("option-{to}"), "{arrow:?}");
        assert!(!lit(&rt).contains(&"option-1.57".into()), "{arrow:?}: two are lit");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt)["value"]["scale"], json!(to));
    }
    // Enter keeps what is chosen, and closes the menu.
    let mut rt = open();
    key(&mut rt, Key::Enter);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());

    // The pointer takes the highlight along, and the arrows go on from there.
    let mut rt = open();
    for (over, lights) in [("option-1.57", "option-1.57"), ("option-2", "option-2"), ("option-1.57", "option-1.57")] {
        let (x, y) = rt.find(over).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(at(&rt), lights);
    }
    key(&mut rt, Key::Down);
    assert_eq!(at(&rt), "option-1.6");
}

/// A letter opens the menu that has the focus where it leads. What follows goes on with the word, and
/// only Enter chooses.
#[test]
fn a_menu_opens_where_typing_leads() {
    let trigger = "system.timezone-trigger";
    let few: Vec<_> = ["Alpha", "Beta", "Bravo", "Bronze", "Charlie", "Delta"].map(String::from).into();
    let many: Vec<_> = (0..40).map(|i| format!("Zone {i}")).chain(["Harbour".into()]).collect();
    let at = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap_or_default()
    };
    let on_trigger = |names: &[String], now: &str| {
        let mut rt = app(choices(names, now), (1040.0, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        while at(&rt) != trigger {
            key(&mut rt, Key::Tab);
        }
        rt
    };
    let lit = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let of = all.iter().filter(|e| e.role == "option" && e.fill.a > 0.0 && !e.exiting);
        of.map(|e| e.path.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    for (typed, to) in [("d", "Delta"), ("b", "Beta"), ("br", "Bravo"), ("bro", "Bronze"), ("bb", "Bravo")] {
        let mut rt = on_trigger(&few, "Charlie");
        for letter in typed.chars() {
            key(&mut rt, Key::Text(letter.to_string()));
        }
        settle(&mut rt);
        assert_eq!(at(&rt), format!("option-{to}"), "{typed}");
        assert_eq!(lit(&rt), [format!("option-{to}")], "{typed}");
        assert!(rt.state.metrics.unsent.is_empty(), "{typed} chose it");
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(asked(&mut rt)["value"], to);
        assert_eq!(at(&rt), trigger, "{typed}: the focus is lost");
    }
    // The arrows go on from there.
    let mut rt = on_trigger(&few, "Charlie");
    key(&mut rt, Key::Text("b".into()));
    key(&mut rt, Key::Text("r".into()));
    key(&mut rt, Key::Down);
    settle(&mut rt);
    assert_eq!(at(&rt), "option-Bronze");
    assert!(!lit(&rt).contains(&"option-Bravo".into()), "two are lit");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert_eq!(at(&rt), trigger);
    // Nothing begins like that, and the slash is for the search of all settings.
    for typed in ["x", "/"] {
        let mut rt = on_trigger(&few, "Charlie");
        key(&mut rt, Key::Text(typed.into()));
        assert!(rt.state.overlay.is_none(), "{typed}");
        assert_eq!(rt.state.search_open, typed == "/");
    }
    // A long one is searched.
    let mut rt = on_trigger(&many, "Zone 3");
    key(&mut rt, Key::Text("h".into()));
    key(&mut rt, Key::Text("a".into()));
    settle(&mut rt);
    assert_eq!(rt.state.typed("menu-find"), "ha");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], "Harbour");
}

/// Letters also lead to a word further on in a name, however the menu was opened. A space among them is a part of
/// the name, and chooses nothing.
#[test]
fn typing_finds_a_word_within_a_name() {
    let names: Vec<_> = ["Brave", "Google Chrome", "Google Earth", "Chromium", "Web-View"].map(String::from).into();
    let at = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap_or_default()
    };
    for by_mouse in [true, false] {
        for (typed, to) in [
            ("chrome", "Google Chrome"),
            // What begins like that comes first.
            ("c", "Chromium"),
            ("e", "Google Earth"),
            ("google e", "Google Earth"),
            ("vi", "Web-View"),
            // Not from within a word.
            ("goo", "Google Chrome"),
        ] {
            let mut rt = app(choices(&names, "Brave"), (1040.0, 1200.0));
            rt.on_key = Some(atmos::ui::on_key);
            if by_mouse {
                press(&mut rt, "system.timezone-trigger");
            } else {
                while at(&rt) != "system.timezone-trigger" {
                    key(&mut rt, Key::Tab);
                }
            }
            for letter in typed.chars() {
                key(&mut rt, Key::Text(letter.to_string()));
            }
            settle(&mut rt);
            assert_eq!(at(&rt), format!("option-{to}"), "{typed}, by mouse: {by_mouse}");
            assert!(rt.state.metrics.unsent.is_empty() && rt.state.overlay.is_some(), "{typed} chose it");
            key(&mut rt, Key::Enter);
            assert_eq!(asked(&mut rt)["value"], to);
        }
    }
    // Nothing has a word like that.
    let mut rt = app(choices(&names, "Brave"), (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    key(&mut rt, Key::Text("o".into()));
    settle(&mut rt);
    assert_eq!(at(&rt), "option-Brave");
    // By itself a space chooses, as in any menu.
    key(&mut rt, Key::Text(" ".into()));
    settle(&mut rt);
    assert!(rt.state.overlay.is_none());
}

/// The arrows open a menu from its button, as Enter and Space do, and in it letters lead to a line.
#[test]
fn a_menu_opens_with_the_arrows() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).map(|key| key.to_string()).unwrap_or_default()
    };
    for opener in [Key::Up, Key::Down, Key::Enter, Key::Text(" ".into())] {
        for (hub, button, menu) in
            [(Hub::Home, "live", "service"), (Hub::Input, "input.caps_lock-trigger", "input.caps_lock")]
        {
            let mut rt = app(machine(hub), (1040.0, 900.0));
            rt.on_key = Some(atmos::ui::on_key);
            for _ in 0..60 {
                if focused(&rt) == button {
                    break;
                }
                key(&mut rt, Key::Tab);
            }
            assert_eq!(focused(&rt), button);
            key(&mut rt, opener.clone());
            settle(&mut rt);
            assert!(matches!(&rt.state.overlay, Some(Overlay::Menu(of)) if of == menu), "{button} with {opener:?}");
            assert!(rt.state.metrics.unsent.is_empty(), "{button} with {opener:?} chose something");
            key(&mut rt, Key::Escape);
            settle(&mut rt);
            assert_eq!(focused(&rt), button);
        }
    }

    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "live");
    for (typed, line) in
        [(Key::Text("r".into()), "service-restart"), (Key::Right, "service-restart"), (Key::Up, "service-collect")]
    {
        key(&mut rt, typed);
        settle(&mut rt);
        assert_eq!(focused(&rt), line);
    }
}

/// The menu of the service has the letters of all other menus, and lines from side to side.
#[test]
fn the_service_menu_looks_like_the_others() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    press(&mut rt, "live");
    let all = rt.elements();
    let names: Vec<_> =
        all.iter().filter(|e| e.path.contains("/service-menu/items/") && e.path.ends_with("/name")).collect();
    assert_eq!(names.len(), 3);
    // The first fills the room beside its switch.
    assert_eq!(names[0].rect[3], names[1].rect[3]);
    for name in &names[1..] {
        let needs = rune::text::advance(name.text.as_deref().unwrap(), atmos::theme::type_::LABEL);
        assert!((name.rect[2] - needs).abs() < 1.5, "{:?} is {} wide, not {needs}", name.text, name.rect[2]);
    }
    let menu = rect_of(&rt, "/service-menu");
    for edge in ["/service-menu/head-edge", "/service-menu/items/edge"] {
        let line = rect_of(&rt, edge);
        assert!((line[0] - menu[0]).abs() < 1.1 && (line[2] - menu[2]).abs() < 2.1, "{edge}: {line:?} in {menu:?}");
    }
}

/// Arrows choose what they come to. Held down, they show each choice, but set only the first and the
/// last, and one step takes all of it back.
#[test]
fn choices_that_are_gone_through_are_one_change() {
    let sent = |rt: &mut Runtime<AppState>, metric: Metric| -> Vec<String> {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        all.iter().filter(|a| a["key"] == metric.name()).map(|a| a["value"].as_str().unwrap().into()).collect()
    };
    let rest = |rt: &mut Runtime<AppState>| (0..30).for_each(|_| _ = rt.frame(1.0 / 60.0));
    for (hub, metric, first, by) in [
        (Hub::Appearance, Metric::AppearanceAccent, "accent-blue", ["teal", "green", "yellow", "orange"]),
        (Hub::Input, Metric::InputAcceleration, "input.acceleration-default", ["flat", "adaptive", "default", "flat"]),
    ] {
        let start = first.rsplit('-').next().unwrap();
        let open = || {
            let mut rt = app(machine(hub), (1040.0, 1600.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            rt.state.metrics.put(metric, single(State::Ok, Value::Text(start.into())));
            rt.invalidate();
            settle(&mut rt);
            // What is chosen already isn't set again.
            press(&mut rt, first);
            assert!(sent(&mut rt, metric).is_empty(), "{first}");
            rt
        };

        let mut rt = open();
        for to in by {
            key(&mut rt, Key::Right);
            assert_eq!(rt.state.metrics.text(metric), Some(to), "it shows at once");
            rt.frame(1.0 / 30.0);
        }
        assert_eq!(sent(&mut rt, metric), [by[0]], "the first doesn't wait");
        rest(&mut rt);
        // Back at the first one, there is nothing left to set.
        let last = if by[3] == by[0] { vec![] } else { vec![by[3].to_string()] };
        assert_eq!(sent(&mut rt, metric), last);
        assert_eq!(rt.state.metrics.text(metric), Some(by[3]));

        assert!(rt.state.go_over(false));
        assert_eq!(sent(&mut rt, metric), [start], "one step takes all of it back");
        assert!(!rt.state.go_over(false), "there is more to take back");
        assert!(rt.state.go_over(true));
        assert_eq!(sent(&mut rt, metric), [by[3]]);

        // One after the other they are changes of their own.
        let mut rt = open();
        for to in &by[..2] {
            key(&mut rt, Key::Right);
            rest(&mut rt);
            assert_eq!(sent(&mut rt, metric), [*to]);
        }
        assert!(rt.state.go_over(false));
        assert_eq!(sent(&mut rt, metric), [by[0]]);

        // Leaving the page sets it at once, rather than never.
        let mut rt = open();
        (0..2).for_each(|_| key(&mut rt, Key::Right));
        press(&mut rt, "nav-home");
        assert_eq!(sent(&mut rt, metric), by[..2]);
    }
}

/// A menu that is searched says what is searched, after its setting.
#[test]
fn the_search_of_a_menu_says_what_it_finds() {
    use atmos::metrics::Offered;
    for (hub, metric, said) in [
        (Hub::System, Metric::SystemTimezone, "Search time zones"),
        (Hub::System, Metric::SystemLanguage, "Search languages"),
        (Hub::System, Metric::SystemFormats, "Search date and number formats"),
        (Hub::Appearance, Metric::AppearanceFont, "Search fonts"),
        (Hub::Input, Metric::InputLayout, "Search keyboard layouts"),
    ] {
        let mut s = machine(hub);
        let mut now = s.metrics.get(metric).clone();
        now.options = (0..30).map(|i| Offered::new(format!("o{i}"), format!("{i}"))).collect();
        s.metrics.put(metric, now);
        let mut rt = app(s, (560.0, 2400.0));
        press(&mut rt, &format!("{}-trigger", metric.name()));
        settle(&mut rt);
        assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == said), "no {said}");
        // On one line, also where the options are narrow.
        let [_, _, room, _] = rect_of(&rt, "/menu-find");
        let needs = rune::text::advance(said, atmos::theme::type_::BODY);
        assert!(needs <= room, "{said} has {room} of {needs}");
        // On a wide page none is wider than its button for that.
        let rt = app(rt.state, (1040.0, 2400.0));
        let [button, menu] = ["trigger", "menu"].map(|of| rect_of(&rt, &format!("/{}-{of}", metric.name())));
        assert_eq!((menu[0], menu[2]), (button[0], button[2]), "{said}");
    }
}

/// The search of a menu is a part of it: a line parts it from the options, its glass stands above their names, and
/// its cross above their check marks.
#[test]
fn the_search_of_a_menu_lines_up_with_its_options() {
    let names: Vec<_> = (0..40).map(|i| format!("Zone {i}")).collect();
    for (w, size) in [(1040.0, 12.0), (560.0, 12.0), (1040.0, 19.0)] {
        let mut s = choices(&names, "Zone 1");
        text_size(&mut s, size);
        let mut rt = app(s, (w, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        write(&mut rt, "zone 1");
        let menu = rect_of(&rt, "system.timezone-menu");
        let line = rect_of(&rt, "/find-edge");
        assert_eq!((line[0], line[2]), (menu[0], menu[2]));
        let list = rect_of(&rt, "/listbox");
        assert!(list[1] >= line[1] + line[3], "{list:?} begins above {line:?}");
        let (glass, name) = (rect_of(&rt, "menu-find-box/glass"), rect_of(&rt, "option-Zone 1 name"));
        assert!((glass[0] - name[0]).abs() < 1.0, "{glass:?} and {name:?}");
        let all = rt.elements();
        let end = |path: &str| {
            let e = all.iter().find(|e| e.path.contains("system.timezone-menu") && e.path.ends_with(path));
            e.map(|e| e.rect[0] + e.rect[2]).unwrap()
        };
        assert!((end("/clear") - end("option-Zone 1/check")).abs() < 4.0, "{} and {}", end("/clear"), end("/check"));
        // So does what is said when nothing is found.
        write(&mut rt, "zone 1q");
        let none =
            rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| t.starts_with("Nothing matches")));
        assert!((none.expect("it says nothing").rect[0] - name[0]).abs() < 1.0);
    }
}

/// Pickers are as wide as a slider with its value, whatever is chosen: below each other they line up, and
/// none changes its size with what is chosen. So is what stands for one that is being read.
#[test]
fn pickers_line_up_with_each_other_and_with_sliders() {
    for size in [(1040.0, 3000.0), (560.0, 3000.0)] {
        for hub in [Hub::Displays, Hub::Workspaces, Hub::Defaults, Hub::Sound, Hub::Appearance, Hub::Input] {
            let edges = |rt: &Runtime<AppState>, ends: &str| {
                let all = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|key| key.ends_with(ends)));
                all.map(|e| [e.rect[0], e.rect[0] + e.rect[2]].map(f32::round)).collect::<Vec<_>>()
            };
            // There is nothing to choose for workspaces with a single display.
            let s = if hub == Hub::Workspaces { with_another_display() } else { machine(hub) };
            let rt = app(s, size);
            let pickers = edges(&rt, "-trigger");
            assert!(!pickers.is_empty(), "{hub:?}");
            assert!(pickers.iter().all(|at| *at == pickers[0]), "{hub:?} {size:?}: {pickers:?}");
            if matches!(hub, Hub::Displays | Hub::Sound | Hub::Appearance | Hub::Input) {
                let sliders = edges(&rt, "-slider");
                assert!(sliders.iter().any(|at| at[0] == pickers[0][0]), "{hub:?} {size:?}: {sliders:?} {pickers:?}");
            }
        }
    }
    // The accent colors begin where the menus of the page do.
    let rt = app(machine(Hub::Appearance), (1040.0, 3000.0));
    let dot = rt.elements().into_iter().find(|e| e.path.contains("/accent-blue") && e.path.ends_with("/dot")).unwrap();
    assert_eq!(dot.rect[0], rect_of(&rt, "/appearance.font-trigger")[0]);
    // Nor is an open menu narrower than its button, whether it can be searched or not.
    for (hub, key) in [(Hub::Defaults, "defaults.agent"), (Hub::System, "system.timezone")] {
        for size in [(1040.0, 1400.0), (560.0, 1400.0)] {
            let mut rt = app(machine(hub), size);
            press(&mut rt, &format!("{key}-trigger"));
            let [button, menu] = ["trigger", "menu"].map(|of| rect_of(&rt, &format!("{key}-{of}")));
            assert!(menu[0] <= button[0] + 0.5, "{key} {size:?}: {menu:?} {button:?}");
            assert!((menu[0] + menu[2] - button[0] - button[2]).abs() < 0.5, "{key} {size:?}: {menu:?} {button:?}");
        }
    }
    // The chosen option stands below what the button says, in the same letters, and its mark below the arrow.
    for (hub, key) in [(Hub::Defaults, "defaults.agent"), (Hub::Bar, "bar.position"), (Hub::System, "system.formats")] {
        let mut rt = app(machine(hub), (560.0, 1400.0));
        press(&mut rt, &format!("{key}-trigger"));
        let elements = rt.elements();
        let at = |within: &str, end: &str| {
            let e = elements.iter().find(|e| e.path.contains(within) && e.path.ends_with(end));
            e.unwrap_or_else(|| panic!("{key}: {within} {end}")).rect
        };
        let trigger = format!("/{key}-trigger");
        let value = rt.state.metrics.text(Metric::ALL.iter().copied().find(|m| m.name() == key).unwrap()).unwrap();
        let option = format!("/option-{value}");
        let ([x, _, _, h], [a, _, _, b]) = (at(&trigger, " now"), at(&option, " name"));
        assert_eq!((x, h), (a, b), "{key}");
        assert_eq!(at(&trigger, "/chevron")[0], at(&option, "/check")[0], "{key}");
    }
    // Nor are choices side by side of another width, and none of their names touches its ends.

    for hub in [Hub::Bar, Hub::Windows, Hub::Input, Hub::Capture, Hub::Power] {
        let rt = app(machine(hub), (1040.0, 3000.0));
        let elements = rt.elements();
        let of = |role: &str| elements.iter().filter(|e| e.role == role).map(|e| e.rect).collect::<Vec<_>>();
        let groups = of("radiogroup");
        assert!(!groups.is_empty(), "{hub:?}");
        for group in &groups {
            assert_eq!((group[0], group[2]), (groups[0][0], 254.0), "{hub:?}");
            let inside = |at: &&[f32; 4]| at[1] >= group[1] && at[1] < group[1] + group[3];
            let ends = of("radio").iter().filter(inside).map(|at| at[0] + at[2]).fold(0.0, f32::max);
            assert_eq!(ends, group[0] + group[2] - 2.0, "{hub:?}");
        }
        for radio in elements.iter().filter(|e| e.role == "radio") {
            let name = radio.label.clone().unwrap_or_default();
            let room = radio.rect[2] - rune::text::advance(&name, atmos::theme::type_::LABEL);
            assert!(room >= 16.0, "{name}: {room}");
        }
    }
    let rt = app(AppState { active_hub: Hub::System, ..AppState::default() }, (1040.0, 1400.0));
    let width = |rt: &Runtime<AppState>, end: &str| {
        rt.elements().into_iter().find(|e| e.path.contains("system.timezone") && e.path.ends_with(end)).unwrap().rect[2]
    };
    assert_eq!(width(&rt, "/reading"), width(&app(machine(Hub::System), (1040.0, 1400.0)), "-trigger"));
}

/// The button of an open menu looks as it does under the pointer, or nothing would tell whose menu it is.
#[test]
fn the_button_of_an_open_menu_stays_lit() {
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    let fill = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).fill
    };
    let first = rt.elements().into_iter().find(|e| e.role == "combobox").and_then(|e| e.key).unwrap();
    for trigger in ["page-menu", "live", &first] {
        let before = fill(&rt, trigger);
        press(&mut rt, trigger);
        settle(&mut rt);
        assert_ne!(fill(&rt, trigger), before, "{trigger} is as if it were closed");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert_eq!(fill(&rt, trigger), before, "{trigger} stays lit");
    }
}

/// A menu that is searched can tell more of its options on a second line. All of them are as high then, also one
/// that has nothing more to tell, or those further down would not be where they are looked for.
#[test]
fn an_option_tells_more_below_its_name() {
    use atmos::metrics::Offered;
    let mut s = machine(Hub::System);
    let mut now = s.metrics.get(Metric::SystemFormats).clone();
    let about = |i: usize| if i == 0 { String::new() } else { format!("{i}/11/2026 14:30") };
    let option = |i: usize| Offered { about: about(i), ..Offered::new(format!("o{i}"), format!("Format {i}")) };
    now.options = (0..30).map(option).collect();
    s.metrics.put(Metric::SystemFormats, now);
    let mut rt = app(s, (1040.0, 1600.0));
    press(&mut rt, "system.formats-trigger");
    settle(&mut rt);
    let boxes: Vec<_> = (0..4).map(|i| rect_of(&rt, &format!("/option-o{i}"))).collect();
    for pair in boxes.windows(2) {
        assert!(pair[0][3] == pair[1][3] && pair[0][3] > 40.0, "{pair:?}");
        assert!(pair[1][1] >= pair[0][1] + pair[0][3], "{pair:?}");
    }
    let [_, y, _, h] = rect_of(&rt, "/option-o2");
    let [_, top, _, high] = rect_of(&rt, "/option-o2/what/words/about");
    assert!(top > y && top + high <= y + h, "it is in its option");
    // Whoever can't see it hears it.
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Format 2" && node["description"] == "2/11/2026 14:30"));
    // The arrows still show the option that they lead to.
    for _ in 0..20 {
        key(&mut rt, Key::Down);
    }
    settle(&mut rt);
    let [_, y, _, h] = rect_of(&rt, "/option-o20");
    let [_, from, _, room] = rect_of(&rt, "/listbox");
    assert!(y >= from && y + h <= from + room, "{y} {h} in {from} {room}");
}

/// An option that is found by another name than its own has that beside it, in the room that its own leaves.
#[test]
fn a_menu_tells_by_which_name_an_option_was_found() {
    use atmos::metrics::Offered;
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    let mut all: Vec<_> = (0..40).map(|i| Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    let zone = |name: &str, also: &str| Offered { also: also.into(), ..Offered::new(name, name) };
    all.push(zone("Kolkata, India", "Asia/Kolkata, Mumbai, Delhi"));
    all.push(zone("A zone with a name as long as the menu that it is in, so that nothing else fits", "Mumbai"));
    zones.options = all;
    s.metrics.put(Metric::SystemTimezone, zones);
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    write(&mut rt, "mumb");
    settle(&mut rt);
    let known = |rt: &Runtime<AppState>| -> Vec<_> {
        let all = rt.elements().into_iter().filter(|e| e.path.ends_with("/known"));
        all.map(|e| (e.text.unwrap_or_default(), e.rect)).collect()
    };
    let found = known(&rt);
    assert_eq!(found.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Mumbai"]);
    let [x, _, w, _] = found[0].1;
    let [name, _, long, _] = rect_of(&rt, "/option-Kolkata, India/what/option-Kolkata, India name");
    let [check, ..] = rect_of(&rt, "/option-Kolkata, India/check");
    assert!(name + long < x && x + w <= check, "{name} {long} {x} {w} {check}");
    // Whoever can't see it hears it, also where it doesn't fit.
    let told = spoken(&rt).iter().filter(|(node, _)| node["description"] == "Mumbai").count();
    assert_eq!(told, 2);
    key(&mut rt, Key::Command('a'));
    write(&mut rt, "kolk");
    settle(&mut rt);
    assert!(known(&rt).is_empty(), "it is found by its own name");
}

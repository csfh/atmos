//! Searching a menu.

use super::choices;
use crate::{app, asked, key, machine, press, rect_of, settle, spoken, text_size, texts, write};
use atmos::metrics::{Metric, Value};
use atmos::state::Overlay;
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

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
    assert_eq!(rt.state.menu.pointed.as_deref(), Some("Zone/304"));
    (0..3).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert_eq!(rt.state.menu.pointed.as_deref(), Some("Zone/331"));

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
    assert_eq!(rt.state.menu.pointed.as_deref(), Some("Zone/305"));
    assert!(typing(&rt), "the pointer took the keyboard from the field");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/306"));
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
        assert_eq!(rt.state.search.open, typed == "/");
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

/// An option that is found by another name than its own has that beside it, in the room that its own leaves.
#[test]
fn a_menu_tells_by_which_name_an_option_was_found() {
    use atmos::metrics::Offered;
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    let mut all: Vec<_> = (0..40).map(|i| Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    let zone = |name: &str, also: &str| Offered {
        also: also.split(", ").map(Into::into).collect(),
        ..Offered::new(name, name)
    };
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

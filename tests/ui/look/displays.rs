//! Displays and their arrangement.

use crate::{app, asked, key, machine, press, reading, rect_of, settle, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::state::Lever;
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::{Value as Json, json};

/// Displays have the names of the page Displays in the menus of Workspaces, too.
#[test]
fn a_display_has_one_name() {
    let shown = |called: [&str; 2]| {
        let mut s = machine(Hub::Workspaces);
        let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
        let mut second = both.rows[0].clone();
        both.rows[0]["called"] = json!(called[0]);
        second["name"] = json!("DP-1");
        second["called"] = json!(called[1]);
        both.rows.push(second);
        s.metrics.put(Metric::DisplaysConnected, both);
        let mut rt = app(s, (1040.0, 1400.0));
        // The fourth is the one that has a display.
        press(&mut rt, "list workspaces.rules 4 Display-trigger");
        settle(&mut rt);
        texts(&rt)
    };
    let two = shown(["Built-in display", "Dell U2723QE"]);
    assert!(["Built-in display", "Dell U2723QE"].iter().all(|name| two.iter().any(|t| t == name)), "{two:?}");
    let twins = ["Dell U2723QE (eDP-1)", "Dell U2723QE (DP-1)"];
    let alike = shown(twins);
    assert!(twins.iter().all(|name| alike.iter().any(|t| t == name)), "{alike:?}");
}

/// Displays are dragged to where they stand, and atmosd is asked once, as one is let go.
#[test]
fn displays_are_arranged_by_dragging() {
    let displays = |rows: &[(&str, [i32; 4])]| {
        let first = machine(Hub::Displays).metrics.get(Metric::DisplaysConnected).rows[0].clone();
        let row = |(name, [x, y, w, h]): &(&str, [i32; 4])| {
            let mut row = first.clone();
            let called = format!("Screen {name}");
            let own = json!({"name": name, "title": called, "called": called, "x": x, "y": y, "width": w, "height": h});
            own.as_object().unwrap().iter().for_each(|(key, value)| row[key] = value.clone());
            row
        };
        Reading { rows: rows.iter().map(row).collect(), ..reading(State::Ok, []) }
    };
    const A: (&str, [i32; 4]) = ("A", [0, 0, 1440, 960]);
    const B: (&str, [i32; 4]) = ("B", [1440, 0, 1920, 1080]);
    let open = |rows: &[(&str, [i32; 4])]| {
        let mut s = machine(Hub::Displays);
        s.metrics.put(Metric::DisplaysConnected, displays(rows));
        let mut rt = app(s, (1040.0, 1200.0));
        rt.poll = Some(atmos::live::poll);
        rt.on_key = Some(atmos::ui::on_key);
        rt.state.metrics.put(Metric::DisplaysConnected, displays(rows));
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let there = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.path.ends_with(key));
    let to = |layout: &str| json!({"op": "actions.run", "key": "displays.arrange", "value": {"layout": layout}});
    assert!(!there(&open(&[A]), "/arrangement"), "one alone has nothing to be beside");

    let mut rt = open(&[A, B]);
    let (a, b) = (rect_of(&rt, "display A"), rect_of(&rt, "display B"));
    assert!(a[0] + a[2] <= b[0] && b[2] > a[2] && (a[1] - b[1]).abs() < 0.6, "{a:?} {b:?}");
    let ground = rect_of(&rt, "/displays-ground");
    assert!(a[0] > ground[0] && b[0] + b[2] < ground[0] + ground[2]);

    // To the left of the other. The others make room as it is held, and nothing is asked yet.
    let from = [b[0] + b[2] / 2.0, b[1] + b[3] / 2.0];
    rt.state.metrics.unsent.clear();
    let drag = |rt: &mut Runtime<AppState>, by: [f32; 2]| {
        rt.pointer_down(from[0], from[1]);
        rt.pointer_move(from[0] + by[0], from[1] + by[1]);
        settle(rt);
    };
    let left = -(a[2] + b[2]);
    rt.pointer_move(from[0], from[1]);
    assert_eq!(rt.cursor(), rune::Cursor::Grab);
    drag(&mut rt, [left, 0.0]);
    assert_eq!(rt.cursor(), rune::Cursor::Grabbing);
    assert!((rect_of(&rt, "display B")[0] - (b[0] + left)).abs() < 1.5, "it isn't under the pointer");
    assert!(there(&rt, "/landing") && rt.state.metrics.unsent.is_empty());
    rt.pointer_up(from[0] + left, from[1]);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), to("A=1920x0 B=0x0"));
    assert!(!there(&rt, "/landing"));
    let (a2, b2) = (rect_of(&rt, "display A"), rect_of(&rt, "display B"));
    assert!(b2[0] + b2[2] <= a2[0], "it went back before atmosd answered: {a2:?} {b2:?}");

    // Refused, it goes back and says why.
    rt.state.metrics.fail("displays.arrange A=1920x0 B=0x0", "the displays did not move".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "display B"), b);
    assert!(texts(&rt).contains(&"The displays did not move.".into()), "{:?}", texts(&rt));

    // A press alone, or a drag that ends where it began, changes nothing.
    rt.state.metrics.unsent.clear();
    drag(&mut rt, [12.0, 3.0]);
    rt.pointer_up(from[0] + 12.0, from[1] + 3.0);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty() && rt.state.hand.held.is_none());

    // Once it is there and is taken back, it is shown where it was.
    let mut rt = open(&[A, B]);
    rt.state.metrics.unsent.clear();
    drag(&mut rt, [left, 0.0]);
    rt.pointer_up(from[0] + left, from[1]);
    settle(&mut rt);
    for (key, answer) in [("moved", [("A", [1920, 0, 1440, 960]), ("B", [0, 0, 1920, 1080])]), ("back", [A, B])] {
        rt.state.metrics.put(Metric::DisplaysConnected, displays(&answer));
        let id = 1_000_000;
        (id..id + 3).for_each(|id| rt.state.metrics.answer(id, Ok(Default::default())));
        rt.invalidate();
        settle(&mut rt);
        let first = rect_of(&rt, "display A")[0] < rect_of(&rt, "display B")[0];
        assert_eq!(first, key == "back", "{key}");
    }

    // Wherever one is taken, there is room to show where it will go.
    const TALL: (&str, [i32; 4]) = ("B", [1440, 0, 1080, 1920]);
    const C: (&str, [i32; 4]) = ("C", [3360, 0, 1920, 1080]);
    for (size, set) in [(1040.0, vec![A, B]), (520.0, vec![A, B]), (1040.0, vec![A, TALL]), (520.0, vec![A, B, C])] {
        for (name, _) in &set {
            for [x, y] in [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
                let mut rt = open(&set);
                rt.set_viewport((size, 1200.0), 1.0);
                settle(&mut rt);
                let [left, top, w, h] = rect_of(&rt, &format!("display {name}"));
                let from = (left + w / 2.0, top + h / 2.0);
                rt.pointer_down(from.0, from.1);
                rt.pointer_move(from.0 + x * 900.0, from.1 + y * 900.0);
                settle(&mut rt);
                let ([gx, gy, gw, gh], [x0, y0, w, h]) = (rect_of(&rt, "/displays-ground"), rect_of(&rt, "/landing"));
                let within = x0 > gx && y0 > gy && x0 + w < gx + gw && y0 + h < gy + gh;
                assert!(within, "{name} by {x} {y} of {} at {size}: {:?}", set.len(), [x0 - gx, y0 - gy, w, h]);
                let [x0, y0, w, h] = rect_of(&rt, &format!("display {name}"));
                let within = x0 >= gx && y0 >= gy && x0 + w <= gx + gw && y0 + h <= gy + gh;
                assert!(within, "{name} by {x} {y} of {} at {size} is out of sight", set.len());
                rt.pointer_up(from.0 + x * 900.0, from.1 + y * 900.0);
            }
        }
    }
}

/// The arrow keys do the same.
#[test]
fn displays_are_arranged_with_the_arrow_keys() {
    let mut s = machine(Hub::Displays);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    second["name"] = json!("DP-1");
    (second["title"], second["called"]) = (json!("Dell U2723QE"), json!("Dell U2723QE"));
    second["x"] = json!(1440);
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    let mut rt = app(s, (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("display DP-1"));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    rt.state.metrics.unsent.clear();
    key(&mut rt, Key::Right);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty(), "it is at the right already");
    key(&mut rt, Key::Left);
    settle(&mut rt);
    let said = asked(&mut rt)["value"]["layout"].as_str().unwrap().to_string();
    assert!(said.starts_with("eDP-1=") && said.contains(" DP-1="), "{said}");
    assert!(on(&rt), "it lost the focus");
}

/// Each display has a card of its own, in the order of the drawing, and all is as high while it is
/// being read as it will be.
#[test]
fn each_display_has_a_card() {
    let mut s = machine(Hub::Displays);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    let own =
        json!({"name": "DP-1", "title": "Dell", "called": "Dell", "x": -1920, "y": 0, "width": 1920, "height": 1080});
    own.as_object().unwrap().iter().for_each(|(key, value)| second[key] = value.clone());
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both.clone());
    let mut rt = app(s, (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.put(Metric::DisplaysConnected, both);
    rt.invalidate();
    settle(&mut rt);
    let (left, right) = (rect_of(&rt, "/card DP-1"), rect_of(&rt, "/card eDP-1"));
    assert!(left[1] + left[3] < right[1], "{left:?} {right:?}");
    // The first has the row that search leads to.
    for (row, card) in [("Scale", left), ("eDP-1 Scale row", right)] {
        let scale = rect_of(&rt, &format!("/list displays.connected {row}"));
        assert!(scale[1] > card[1] && scale[1] + scale[3] <= card[1] + card[3], "{scale:?} isn't in {card:?}");
    }
    let identify = rect_of(&rt, "/displays.identify button");
    assert!(right[1] + right[3] < identify[1]);

    let mut s = machine(Hub::Displays);
    s.memory = rt.state.memory.clone();
    s.metrics.put(Metric::DisplaysConnected, reading(State::Pending, []));
    let reading = app(s, (1040.0, 1400.0));
    let while_read = rect_of(&reading, "/displays.identify button");
    assert!((while_read[1] - identify[1]).abs() < 4.0, "{while_read:?} becomes {identify:?}");
}

/// One display alone needs no telling apart, so there is no button for it, and a search leads to the page. The
/// note on what is undone stands on the page itself, as it is about all cards.
#[test]
fn one_display_has_nothing_to_identify() {
    let mut s = machine(Hub::Displays);
    assert_eq!(s.metrics.get(Metric::DisplaysConnected).rows.len(), 1);
    let has = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Identify displays");
    let found = |s: &mut AppState| {
        s.search.query = "identify".into();
        let found = s.found().iter().map(|f| f.label).collect::<Vec<_>>();
        s.search.query.clear();
        found
    };
    assert_eq!(found(&mut s), ["Displays"]);
    let mut second = s.metrics.get(Metric::DisplaysConnected).clone();
    let rt = app(s, (1040.0, 1400.0));
    assert!(!has(&rt));
    let (card, note) = (rect_of(&rt, "/card eDP-1"), rect_of(&rt, "note Changes are undone after"));
    assert!(note[1] >= card[1] + card[3], "{note:?} is in {card:?}");

    // Until it is read, it is as it was the last time.
    let mut s = machine(Hub::Displays);
    s.memory = rt.state.memory.clone();
    s.metrics.put(Metric::DisplaysConnected, reading(State::Pending, []));
    assert!(!has(&app(s, (1040.0, 1400.0))));

    let mut other = second.rows[0].clone();
    other["name"] = json!("DP-1");
    second.rows.push(other);
    let mut s = machine(Hub::Displays);
    s.metrics.put(Metric::DisplaysConnected, second);
    assert_eq!(found(&mut s), ["Identify displays"]);
    assert!(has(&app(s, (1040.0, 1400.0))));
}

/// With several displays each has its own brightness in its card. One alone has it further down.
#[test]
fn each_display_has_its_own_brightness() {
    let two = |s: &mut AppState| {
        let mut rows = s.metrics.get(Metric::DisplaysConnected).rows.clone();
        let more =
            json!({"name": "DP-2", "title": "Dell U2720Q", "called": "Dell U2720Q", "x": 1440, "focused": false});
        let mut other = rows[0].clone();
        more.as_object().unwrap().iter().for_each(|(name, value)| other[name] = value.clone());
        rows.push(other);
        s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    };
    let light = |s: &mut AppState, rows: Json| {
        let rows = rows.as_array().unwrap().clone();
        s.metrics.put(Metric::DisplaysLight, Reading { rows, ..reading(State::Ok, []) });
    };
    let (first, second) = ("displays.brightness eDP-1-slider", "displays.brightness DP-2-slider");
    let rt = app(machine(Hub::Displays), (1040.0, 1600.0));
    assert!(rt.find("displays.brightness-slider").is_some() && rt.find(first).is_none());

    let mut s = machine(Hub::Displays);
    two(&mut s);
    light(&mut s, json!([{"name": "eDP-1", "brightness": 62}, {"name": "DP-2", "brightness": 30}]));
    let mut rt = app(s, (1040.0, 1600.0));
    assert!(rt.find("displays.brightness-slider").is_none(), "of which display?");
    let card = |rt: &Runtime<AppState>, name: &str| rect_of(rt, &format!("/card {name}"));
    for (key, name) in [(first, "eDP-1"), (second, "DP-2")] {
        let (y, card) = (rt.find(key).unwrap().1, card(&rt, name));
        assert!(card[1] < y && y < card[1] + card[3], "{key} is not in its card");
    }
    let height = card(&rt, "DP-2")[3];
    assert!(texts(&rt).contains(&"62%".into()) && texts(&rt).contains(&"30%".into()));

    // Who searches for the setting is led to the first.
    let fill = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).unwrap().fill.a;
    let rows = ["/displays.brightness", "/displays.brightness DP-2"];
    assert_eq!(rows.map(|row| fill(&rt, row) > 0.0), [false, false]);
    rt.state.arrival.sought = Some("displays.brightness".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rows.map(|row| fill(&rt, row) > 0.0), [true, false]);
    rt.state.arrival.sought = None;

    // It sets that one, and shows it at once.
    let set = |to: f64| json!({"op": "actions.run", "key": "displays.set_brightness", "value": {"display": "DP-2", "brightness": to}});
    press(&mut rt, second);
    let to = asked(&mut rt)["value"]["brightness"].as_f64().unwrap();
    assert!((45.0..=55.0).contains(&to), "{to}");
    assert_eq!(rt.state.level(&Lever::of(Metric::DisplaysBrightness, "DP-2")), Some(to));
    assert!(texts(&rt).contains(&"62%".into()) && texts(&rt).contains(&format!("{to:.0}%")));
    key(&mut rt, Key::Right);
    assert_eq!(asked(&mut rt), set(to + 1.0));

    // It can be typed, too.
    press(&mut rt, "displays.brightness DP-2 type");
    assert!(texts(&rt).contains(&"Brightness: Dell U2720Q".into()), "{:?}", texts(&rt));
    write(&mut rt, "400");
    press(&mut rt, "dialog-accept");
    assert!(
        rt.state.metrics.unsent.is_empty() && texts(&rt).contains(&"The highest value is 100%.".into()),
        "{:?}",
        texts(&rt)
    );
    write(&mut rt, "\u{8}");
    key(&mut rt, Key::Escape);
    press(&mut rt, "displays.brightness DP-2 type");
    write(&mut rt, "25");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), set(25.0));

    // One that can't tell says so, and its card is no smaller.
    light(&mut rt.state, json!([{"name": "eDP-1", "brightness": 62}]));
    rt.state.overlay = None;
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find(second).is_none() && texts(&rt).contains(&"Not reported by this display".into()));
    assert!((card(&rt, "DP-2")[3] - height).abs() < 0.6);
}

/// Two displays of one model are told apart in what is heard, and where a brightness is typed.
#[test]
fn twin_displays_are_told_apart() {
    let mut s = machine(Hub::Displays);
    let one = s.metrics.get(Metric::DisplaysConnected).rows[0].clone();
    let twin = |(i, name): (usize, &str)| {
        let mut row = one.clone();
        for (column, value) in [
            ("name", json!(name)),
            ("title", json!("Dell U2720Q")),
            ("called", json!(format!("Dell U2720Q ({name})"))),
            ("x", json!(i * 1440)),
        ] {
            row[column] = value;
        }
        row
    };
    let rows = ["DP-1", "DP-2"].into_iter().enumerate().map(twin).collect();
    s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    let rows = ["DP-1", "DP-2"].map(|name| json!({"name": name, "brightness": 40})).to_vec();
    s.metrics.put(Metric::DisplaysLight, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    let named: Vec<_> = rt.elements().into_iter().filter(|e| e.role == "slider").filter_map(|e| e.label).collect();
    for name in ["DP-1", "DP-2"] {
        assert_eq!(named.iter().filter(|label| label.contains(name)).count(), 1, "{named:?}");
    }
    press(&mut rt, "displays.brightness DP-2 type");
    assert!(texts(&rt).iter().any(|t| t.starts_with("Brightness") && t.contains("DP-2")), "{:?}", texts(&rt));
}

/// Tab goes through the drawn displays as they stand, whichever the machine lists first.
#[test]
fn displays_are_reached_from_left_to_right() {
    let mut s = machine(Hub::Displays);
    let one = s.metrics.get(Metric::DisplaysConnected).rows[0].clone();
    let at = |(name, x): (&str, i32)| {
        let mut row = one.clone();
        (row["name"], row["x"]) = (json!(name), json!(x));
        row
    };
    let rows = [("RIGHT", 1440), ("LEFT", 0)].map(at).to_vec();
    s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    let mut order = Vec::new();
    for _ in 0..8 {
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        let on = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap_or_default();
        order.extend(on.strip_prefix("display ").map(String::from));
    }
    assert_eq!(order, ["LEFT", "RIGHT"]);
}

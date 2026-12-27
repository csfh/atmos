//! What things look like, and that they can be seen and pressed.

use super::is_one_switch;
use crate::{app, machine, on_trial, press, reading, rect_of, settle, spoken};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Whatever else is in their rows, switches and bars stand in a line.
#[test]
fn what_is_alike_lines_up() {
    let rights = |hub: Hub, end: &str| {
        let rt = app(machine(hub), (1040.0, 2400.0));
        let page = rt.elements().into_iter().filter(|e| e.path.ends_with(end));
        let ends: Vec<_> = page.map(|e| (e.rect[0], e.rect[0] + e.rect[2])).collect();
        assert!(ends.len() > 1, "{hub:?}: {} of {end}", ends.len());
        ends
    };
    let (_, line) = rights(Hub::Accessibility, "/switch")[0];
    for hub in [Hub::Accessibility, Hub::Applications, Hub::Services, Hub::Hooks, Hub::Workspaces, Hub::Security] {
        for (_, right) in rights(hub, "/switch") {
            assert!((right - line).abs() < 0.6, "{hub:?}: a switch ends at {right}, not {line}");
        }
    }
    // On a narrow page the names of settings are whole, and on one line: they wrap rather than end
    // in an ellipsis.
    for hub in [Hub::Idle, Hub::Input] {
        let rt = app(machine(hub), (560.0, 2400.0));
        let all = rt.elements();
        let names: Vec<_> =
            all.iter().filter(|e| e.path.contains("/labels/title/") && e.path.ends_with("label")).collect();
        assert!(names.len() > 5, "{hub:?}");
        assert!(names.iter().all(|e| e.rect[3] < 24.0), "{hub:?}: a name takes two lines");
    }
    let bars = rights(Hub::Disks, "/level-box");
    assert!(bars.iter().all(|bar| *bar == bars[0]), "{bars:?}");
}

/// Whatever can be pressed shows that it is pointed at, and that it is held down. Only what is
/// chosen already doesn't, as pressing it does nothing.
#[test]
fn controls_answer_the_pointer() {
    let away = (1039.0, 2399.0);
    let look = |rt: &Runtime<AppState>, path: &str| {
        let of = rt.elements().into_iter().filter(|e| e.path.starts_with(path));
        of.map(|e| (e.fill, e.text_color, e.hover, e.press, e.scale)).collect::<Vec<_>>()
    };
    let wait = |rt: &mut Runtime<AppState>| (0..8).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let mut roles = std::collections::BTreeSet::new();
    for hub in [Hub::Home, Hub::Bar, Hub::Capture, Hub::Workspaces, Hub::Bluetooth] {
        let mut rt = app(machine(hub), (1040.0, 2400.0));
        let all = rt.elements();
        let chosen = all.iter().filter(|e| e.key.as_deref() == Some("thumb")).map(|e| e.rect[0]).collect::<Vec<_>>();
        let controls =
            all.iter().filter(|e| e.focusable && matches!(e.role, "button" | "radio" | "switch" | "combobox"));
        for e in controls.filter(|e| e.role != "radio" || !chosen.contains(&e.rect[0])) {
            let (x, y) = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
            rt.pointer_move(away.0, away.1);
            wait(&mut rt);
            let rest = look(&rt, &e.path);
            rt.pointer_move(x, y);
            wait(&mut rt);
            let over = look(&rt, &e.path);
            rt.pointer_down(x, y);
            wait(&mut rt);
            let held = look(&rt, &e.path);
            rt.pointer_move(away.0, away.1);
            rt.pointer_up(away.0, away.1);
            assert!(rest != over, "{hub:?}: {} doesn't show that it is pointed at", e.path);
            assert!(over != held, "{hub:?}: {} doesn't show that it is held", e.path);
            roles.insert(e.role);
        }
    }
    assert_eq!(roles.len(), 4, "{roles:?}");
}

/// Of a few choices only the chosen one has a box: the name of another lights up under the pointer.
#[test]
fn one_choice_looks_chosen() {
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    // What is drawn there: whether there is a box, and the color of the name.
    let drawn = |rt: &Runtime<AppState>, end: &str| {
        let [x, y, w, h] = rect_of(rt, end);
        let within = |r: &[f32; 4]| r[0] >= x - 1.0 && r[0] + r[2] <= x + w + 1.0 && r[1] >= y - 1.0 && r[1] < y + h;
        let there: Vec<_> = rt.instances.iter().filter(|i| within(&i.rect)).collect();
        let is_box = |r: &[f32; 4]| r[2] >= w - 2.0;
        let boxed = there.iter().any(|i| is_box(&i.rect) && i.fill[3] > 0.0);
        (boxed, there.iter().find(|i| !is_box(&i.rect)).unwrap().fill)
    };
    let (chosen, other) = ("bar.position-bottom", "bar.position-left");
    let (boxed, bright) = drawn(&rt, chosen);
    assert!(boxed);
    let (boxed, quiet) = drawn(&rt, other);
    assert!(!boxed && quiet != bright);
    let [x, y, w, h] = rect_of(&rt, other);
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(drawn(&rt, other), (false, bright));
}

/// Where a row is marked, what is chosen in it stands out as much as elsewhere.
#[test]
fn a_choice_stands_out_in_a_marked_row() {
    let track = |sought: Option<&str>| {
        let mut s = machine(Hub::Bar);
        s.arrival.sought = sought.map(Into::into);
        let rt = app(s, (1040.0, 900.0));
        let row = rt.elements().into_iter().find(|e| e.path.ends_with("bar.position-options"));
        let track = row.unwrap().fill;
        assert_eq!(track.a, 1.0, "what is behind it shows through");
        track
    };
    assert_eq!(track(Some("bar.position")), track(None));
}

/// What can be pressed in a row doesn't look like what the row tells.
#[test]
fn buttons_dont_look_like_values() {
    for (hub, value, button) in [
        (Hub::Profiles, "In use", "Use"),
        (Hub::Network, "Connected", "Disconnect"),
        (Hub::Services, "Running", "Stop"),
    ] {
        let rt = app(machine(hub), (1040.0, 2400.0));
        let all = rt.elements();
        let color = |words: &str| {
            let of = all.iter().find(|e| e.text.as_deref() == Some(words) && e.path.contains("/control/"));
            of.unwrap_or_else(|| panic!("{hub:?}: no {words}")).text_color.unwrap()
        };
        assert_ne!(color(value), color(button), "{hub:?}");
    }
}

/// Every text on every page can be read on what is drawn under it, in themes that make it hard.
#[test]
fn every_text_can_be_read_on_what_is_under_it() {
    use atmos::theme::{Paint, contrast, laid};
    let mut poor = std::collections::BTreeMap::new();
    for (theme, colors) in [
        ("everforest", ["#2d353b", "#d3c6aa", "#7fbbb3"]),
        ("starship", ["#1c1c1e", "#f5f5f7", "#ff9f0a"]),
        ("vantablack", ["#000000", "#ffffff", "#8d8d8d"]),
        ("latte", ["#eff1f5", "#4c4f69", "#1e66f5"]),
        ("dazzle dawn", ["#f5f1ea", "#111111", "#00c2ee"]),
    ] {
        let themed = |hub: Hub| {
            let mut s = machine(hub);
            let names = ["background", "foreground", "accent"];
            let rows = names.iter().zip(colors).map(|(name, value)| json!({"name": name, "value": value})).collect();
            s.metrics.put(Metric::AppearanceColors, Reading { rows, ..reading(State::Ok, []) });
            s
        };
        let mut look = |rt: &Runtime<AppState>, place: String| {
            let all = rt.elements();
            let page = Paint::new(rt.state.palette(), false, 1.0).t.bg;
            for e in all.iter().filter(|e| e.opacity > 0.99 && !e.exiting) {
                let (Some(words), Some(color)) = (&e.text, e.text_color) else { continue };
                if words.trim().is_empty() {
                    continue;
                }
                let mut fills = vec![e.fill];
                let mut up = e.parent;
                while let Some(i) = up {
                    fills.push(all[i].fill);
                    up = all[i].parent;
                }
                let under = fills.iter().rev().fold(page, |under, fill| laid(*fill, under));
                let got = contrast(laid(color, under), under);
                if got < 4.49 {
                    poor.entry(format!(
                        "{place}: {words:?} {}",
                        e.path.split('/').rev().take(3).collect::<Vec<_>>().join("<")
                    ))
                    .or_insert_with(Vec::new)
                    .push(format!("{theme} {got:.2}"));
                }
            }
        };
        for hub in Hub::ALL {
            look(&app(themed(*hub), (1040.0, 4000.0)), format!("{hub:?}"));
        }
        let mut s = themed(Hub::Sound);
        on_trial(&mut s);
        look(&app(s, (1040.0, 900.0)), "bar".into());
        let mut s = themed(Hub::Sound);
        s.metrics.lose(Some("the Atmos service stopped"));
        s.gone = Some((0.0, true));
        look(&app(s, (1040.0, 900.0)), "strip".into());
        let mut s = themed(Hub::Sound);
        s.open_search();
        look(&app(s, (1040.0, 900.0)), "search".into());
        let mut rt = app(themed(Hub::Displays), (1040.0, 900.0));
        press(&mut rt, "list displays.connected eDP-1 Scale-trigger");
        look(&rt, "menu".into());
        let mut rt = app(themed(Hub::System), (1040.0, 2400.0));
        press(&mut rt, "system.hostname button");
        look(&rt, "dialog".into());
    }
    let poor: Vec<_> = poor.iter().map(|(what, where_)| format!("{what}: {}", where_.join(", "))).collect();
    assert!(poor.is_empty(), "\n{}", poor.join("\n"));
}

/// Corners are as those of the desktop's windows: square on all pages where those are, apart from what
/// is round by nature.
#[test]
fn corners_follow_those_of_windows() {
    let rounded = |hub: Hub, px: f64| {
        let mut s = machine(hub);
        s.metrics.put(Metric::WindowsRounding, reading(State::Ok, [(String::new(), px)]));
        app(s, (1040.0, 2400.0))
    };
    let of = |rt: &Runtime<AppState>, end: &str| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).radius
    };
    for &hub in Hub::ALL.iter() {
        for e in rounded(hub, 0.0).elements() {
            // A switch with the room around it, a knob, a dot, a level, a line, or a picture of somebody.
            let [_, _, w, h] = e.rect;
            let part = e.path.rsplit('/').next().unwrap();
            let pill =
                e.radius >= w.min(h) / 2.0 - 0.1 || part.ends_with("switch") || part == "level" || part == "halo";
            // Omarchy's dock and the icons on it are round everywhere, and drawn as they are.
            let pill = pill || e.path.contains("/screen/dock/shelf");
            assert!(e.radius == 0.0 || pill, "{hub:?}: {} has corners of {}", e.path, e.radius);
        }
    }
    for (px, button, segment) in [(0.0, 0.0, 0.0), (6.0, 6.0, 4.0), (7.0, 7.0, 5.0), (40.0, 10.0, 8.0)] {
        let rt = rounded(Hub::Windows, px);
        assert!((of(&rt, "/nav-windows") - button).abs() < 0.01, "{px}: {}", of(&rt, "/nav-windows"));
        assert!((of(&rt, "/thumb") - segment).abs() < 0.01, "{px}: {}", of(&rt, "/thumb"));
        // The preview shows a window as it is, at its scale.
        assert!((of(&rt, "/w1") - px as f32 * 0.4).abs() < 0.01, "{px}: {}", of(&rt, "/w1"));
    }
    // Before atmosd has said anything they are as the last time.
    let mut s = AppState::default();
    assert_eq!(s.rounding(), 7.0);
    s.memory.rounding = Some(0.0);
    assert_eq!(s.rounding(), 0.0);
}

/// What can be pressed is at least as large as accessibility guidelines ask for, however small it is drawn, and
/// has a name that nothing else on its page has.
#[test]
fn all_that_is_pressed_is_large_enough_and_has_its_own_name() {
    const LEAST: f32 = 24.0;
    let roles = ["button", "switch", "slider", "combobox", "link", "radio"];
    let mut seen = 0;
    for width in [1040.0, 560.0] {
        for &hub in Hub::ALL {
            let rt = app(machine(hub), (width, 6000.0));
            for e in rt.elements().into_iter().filter(|e| roles.contains(&e.role)) {
                let [_, _, w, h] = e.rect;
                assert!(w >= LEAST && h >= LEAST, "{hub:?} at {width}: {:?} is {w} by {h}", e.key);
            }
            let mut names = std::collections::BTreeSet::new();
            for (node, _) in spoken(&rt) {
                let role = node["role"].as_str().unwrap_or_default().to_lowercase();
                if roles.contains(&role.as_str()) {
                    let name = node["name"].as_str().unwrap_or_default().to_string();
                    assert!(!name.trim().is_empty(), "{hub:?} at {width}: a {role} has no name: {node}");
                    let new = names.insert((role, name.clone()));
                    assert!(new || is_one_switch(hub, &name), "{hub:?} at {width}: “{name}” is there twice");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 600, "only {seen} names");
}

/// A filled row at the end of a card with round corners would cut a piece out of its edge.
#[test]
fn nothing_lies_over_the_round_corners_of_a_card() {
    let mut cards = 0;
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        s.metrics.put(Metric::WindowsRounding, reading(State::Ok, [(String::new(), 40.0)]));
        let rt = app(s, (1040.0, 6000.0));
        let all = rt.elements();
        for card in all.iter().filter(|e| e.path.split('/').next_back().is_some_and(|key| key.starts_with("card-"))) {
            let [x, y, w, h] = card.rect;
            assert!(card.radius > 12.0, "{hub:?}: {} has corners of {}", card.path, card.radius);
            cards += 1;
            let within = format!("{}/", card.path);
            for e in all.iter().filter(|e| e.path.starts_with(&within) && e.fill.a > 0.0) {
                // How far the round corner of the one reaches beyond that of the other, on the diagonal.
                let [left, top] = [e.rect[0] - x, e.rect[1] - y];
                let [right, bottom] = [x + w - e.rect[0] - e.rect[2], y + h - e.rect[1] - e.rect[3]];
                for side in [left, right] {
                    for end in [top, bottom] {
                        let (own, of) = (e.radius, card.radius);
                        let [a, b] = [of - own - side, of - own - end];
                        if a > 0.0 && b > 0.0 {
                            assert!(a.hypot(b) + own <= of, "{hub:?}: {} is over the corner of its card", e.path);
                        }
                    }
                }
            }
        }
    }
    assert!(cards > 40, "{cards}");
}

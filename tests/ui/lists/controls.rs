//! The controls of a row.

use crate::{app, asked, key, machine, press, reading, rect_of, settle, spoken, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::state::{Landing, Ringed};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Two processes of one program are two things to end.
#[test]
fn controls_of_things_with_one_title_are_told_apart() {
    let process = |pid: &str, name: &str| json!({"pid": pid, "name": name, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": 1, "app": "", "icon": ""});
    let mut s = machine(Hub::Monitor);
    let rows = [process("7", "firefox"), process("8", "firefox"), process("9", "waybar")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table).unwrap());
    let rt = app(s, (1040.0, 6000.0));
    let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    for name in ["End: firefox, Process 7", "End: firefox, Process 8", "Force quit: firefox, Process 8", "End: waybar"]
    {
        assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{name}");
    }
}

/// A row of a list with nothing but a switch is that switch, by its name too, as a setting is.
#[test]
fn a_row_with_only_a_switch_is_one() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 900.0));
    let row = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.role == "switch").map(|e| (e.key.clone().unwrap(), e.rect)).unwrap()
    };
    let (key, [x, y, w, h]) = row(&rt);
    assert!(w > 400.0, "{key} is {w} wide");
    // On the name, on the empty middle, and on the switch itself.
    for at in [x + 70.0, x + w / 2.0, x + w - 30.0] {
        let before = rt.state.metrics.unsent.len();
        rt.pointer_move(at, y + h / 2.0);
        rt.pointer_down(at, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(at, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.metrics.unsent.len() > before, "nothing at {at}");
        rt.state = machine(Hub::Applications);
        rt.invalidate();
        settle(&mut rt);
    }
    // Its words are said once.
    let node = spoken(&rt).into_iter().map(|(node, _)| node).find(|n| n["key"] == key.as_str()).unwrap();
    assert!(node["name"].as_str().unwrap().starts_with("Starts at login: "));
    let name = node["name"].as_str().unwrap().trim_start_matches("Starts at login: ").to_string();
    assert!(!node["children"].to_string().contains(&name), "{}", node["children"]);

    // Beside buttons, a switch is only itself.
    let rt = app(machine(Hub::Services), (1040.0, 900.0));
    assert!(rt.elements().iter().filter(|e| e.role == "switch").all(|e| e.rect[2] < 60.0));
}

/// A key may be let go before what it opened was read. Then the first control of the row is told from its
/// key, and never another than has the focus.
#[test]
fn the_first_control_of_a_row_is_known() {
    use atmos::pages::{Found, Item};
    let mut rt = app(crate::unread(Hub::Home, AppState::default().memory), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    key(&mut rt, Key::Text("/".into()));
    settle(&mut rt);
    write(&mut rt, "inner gaps");
    key(&mut rt, Key::Enter);
    rt.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() });
    settle(&mut rt);
    assert_eq!(rt.state.arrival.ringed, None);
    let gaps = machine(Hub::Windows).metrics.get(Metric::WindowsGapsIn).clone();
    rt.state.metrics.put(Metric::WindowsGapsIn, gaps);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.arrival.ringed, Some(Ringed::In("windows.gaps_in".into(), 0)));
    key(&mut rt, Key::Tab);
    rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(&mut rt);
    assert_eq!(rt.state.arrival.ringed, None, "it goes with the focus");

    let (mut known, mut all) = (0, 0);
    for hub in Hub::ALL {
        let mut rt = app(machine(*hub), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        let mut rows = Vec::new();
        for item in atmos::pages::of(*hub).iter().flat_map(|section| section.items) {
            rows.push(item.key());
            if let Item::List(list) = item {
                rows.extend(list.entries(&rt.state).iter().map(|entry| format!("{} {}", item.key(), entry.key)));
            }
        }
        if *hub == Hub::Appearance {
            rows.push("theme-catppuccin-latte".into());
        }
        for row in rows {
            let row = row.replace('/', "∕");
            let found = Found { hub: *hub, key: Some(row.clone()), label: "", section: "", thing: None };
            key(&mut rt, Key::Text("/".into()));
            key(&mut rt, Key::Text("a".into()));
            rt.update(move |s: &mut AppState, _| s.lead(&found, ""));
            rt.frame(1.0 / 60.0);
            // Now it has been read.
            rt.state.arrival.landing = Some(Landing::Start);
            rt.invalidate();
            rt.frame(1.0 / 60.0);
            let shown: Vec<_> = rt.elements().into_iter().map(|e| (e.path, e.focused, e.focusable)).collect();
            let last = |path: &str| path.rsplit('/').next().unwrap_or_default().to_string();
            let focused =
                shown.iter().find(|(_, focused, _)| *focused).map(|(path, ..)| last(path)).unwrap_or_default();
            let there = |key: &str| shown.iter().any(|(path, ..)| last(path) == key);
            let told = atmos::ui::first_control(&rt.state, &row, there);
            // What can't have the focus shows no ring, whatever its key.
            let takes = |key: &String| shown.iter().any(|(path, _, focusable)| *focusable && last(path) == *key);
            assert!(told.as_ref().is_none_or(|key| *key == focused || !takes(key)), "{told:?}, {focused}");
            all += usize::from(focused != "landing");
            known += usize::from(told.as_ref() == Some(&focused));
        }
    }
    assert!(known * 10 > all * 8, "{known} of {all}");
}

/// In high contrast such a button has an edge like every other control, and it is that which ends where the
/// others do. What stands before the buttons stays in its column.
#[test]
fn quiet_buttons_have_an_edge_in_high_contrast() {
    for (high, width) in [(false, 1040.0), (true, 1040.0), (false, 560.0), (true, 560.0)] {
        let shown = |hub| {
            let mut s = machine(hub);
            s.metrics
                .put(Metric::AccessibilityHighContrast, crate::single(State::Ok, atmos::metrics::Value::Flag(high)));
            app(s, (width, 2000.0))
        };
        let mut rt = shown(Hub::Bluetooth);
        settle(&mut rt);
        let edged = |rt: &Runtime<AppState>, [x, y, w, h]: [f32; 4]| {
            let at =
                |r: [f32; 4]| [(r[0], x), (r[1], y), (r[2], w), (r[3], h)].iter().all(|(a, b)| (a - b).abs() < 1.0);
            rt.instances.iter().any(|i| at(i.rect) && i.border[3] > 0.2 && i.params[0] > 0.0)
        };
        let nearby =
            rt.elements().into_iter().find(|e| e.path.ends_with(" button 0") && e.path.contains("bluetooth.nearby"));
        let pair = nearby.unwrap().rect;
        assert_eq!(edged(&rt, pair), high, "{width}: {pair:?}");
        let scan = rect_of(&rt, "bluetooth.scan button");
        // All is drawn smaller in the narrow window.
        let unit = scan[3] / 28.0;
        let over = (pair[0] + pair[2] - scan[0] - scan[2]) / unit;
        assert!((over - if high { 0.0 } else { 8.0 }).abs() < 0.6, "high {high} at {width}: {over}");

        let mut rt = shown(Hub::Sentinel);
        settle(&mut rt);
        let of =
            |e: &rune::runtime::ElementInfo| e.path.contains("list system.processes") && e.path.ends_with("amount-box");
        let ends: Vec<_> = rt.elements().iter().filter(|e| of(e)).map(|e| e.rect[0] + e.rect[2]).collect();
        assert!(ends.len() >= 3 && ends.iter().all(|end| (end - ends[0]).abs() < 0.6), "high {high}: {ends:?}");
    }
}

/// Whether there is anything to update stands beside the button that does it, on the page without the list.
#[test]
fn the_update_button_says_how_much_there_is() {
    let rows = |names: &[&str]| {
        let row = |name: &&str| json!({"name": name, "version": "1.0-1", "available": "1.1-1"});
        let rows: Vec<_> = names.iter().map(row).collect();
        serde_json::from_value::<Reading>(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    assert!(atmos::pages::metrics(Hub::System).contains(&Metric::SoftwareUpdates));
    let mut rt = app(machine(Hub::System), (1040.0, 1400.0));
    for (names, says) in [(&[][..], "Up to date"), (&["one"], "1 update"), (&["one", "two"], "2 updates")] {
        rt.state.metrics.put(Metric::SoftwareUpdates, rows(names));
        rt.invalidate();
        settle(&mut rt);
        assert!(texts(&rt).iter().any(|text| text == says), "{says}: {:?}", texts(&rt));
    }
    // The number leads to what it counts, and going back is to it.
    let count = "system.update count";
    assert_eq!(spoken(&rt).iter().filter(|(node, _)| node["name"] == "Show 2 updates").count(), 1);
    press(&mut rt, count);
    assert_eq!(rt.state.active_hub, Hub::Software);
    assert_eq!(rt.state.arrival.sought.as_deref(), Some("list software.updates"));
    assert!(texts(&rt).contains(&"one".into()));
    rt.state.go_back(false);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::System);
    rt.state.metrics.put(Metric::SoftwareUpdates, rows(&[]));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find(count).is_none(), "there is nothing to show");

    // What isn't known is not "Up to date".
    rt.state.metrics.put(Metric::SoftwareUpdates, reading(State::Failed, []));
    rt.invalidate();
    settle(&mut rt);
    let all = texts(&rt);
    assert!(
        !all.iter().any(|text| text.ends_with("updates") && text.starts_with('2') || text == "Up to date"),
        "{all:?}"
    );
}

/// A program whose crashes one hears of is silenced where they are counted, unless one hears of none.
#[test]
fn a_program_that_crashes_is_silenced() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    let last = (now - 3.5 * 3600.0) * 1000.0;
    let rows = json!([
        {"name": "paint", "path": "~/bin/paint", "times": 1250.0, "notify": true, "last": last},
        {"name": "tool", "path": "/usr/bin/tool", "times": 1.0, "notify": true},
        {"name": "noisy", "path": "", "times": 0.0, "notify": false},
    ]);
    let table = || serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    for (all, sent) in [(true, 1), (false, 0)] {
        for width in [560.0, 1040.0] {
            let mut s = machine(Hub::Diagnostics);
            s.metrics.put(Metric::DiagnosticsCrashes, table());
            s.metrics.put(Metric::TweaksCrashReports, crate::single(State::Ok, atmos::metrics::Value::Flag(all)));
            let mut rt = app(s, (width, 3000.0));
            for says in ["1250 crashes", "1 crash", "No crashes", "Last crash 3 h ago · ~/bin/paint", "/usr/bin/tool"]
            {
                assert!(texts(&rt).iter().any(|t| t == says), "{says}: {:?}", texts(&rt));
            }
            if let Some((x, y)) = rt.find("list diagnostics.crashes paint switch") {
                rt.pointer_move(x, y);
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                settle(&mut rt);
            }
            assert_eq!(rt.state.metrics.unsent.len(), sent, "all of them: {all}");
            // One without a crash has none to look into.
            assert!(rt.find("list diagnostics.crashes noisy button 0").is_none());
            if all {
                let value = json!({"name": "paint", "on": false});
                assert_eq!(
                    asked(&mut rt),
                    json!({"op": "actions.run", "key": "diagnostics.notify_crashes", "value": value})
                );
                press(&mut rt, "list diagnostics.crashes tool button 0");
                let value = json!({"name": "tool"});
                assert_eq!(
                    asked(&mut rt),
                    json!({"op": "actions.run", "key": "diagnostics.diagnose_crash", "value": value})
                );
            }
        }
    }
}

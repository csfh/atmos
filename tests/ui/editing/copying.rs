//! Copying what is shown.

use super::{can, held, offered, right_click, window};
use crate::{key, plain, press, reading, rect_of, settle, single};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::clipboard::MemoryClipboard;
use rune::{Key, Runtime};
use serde_json::json;

/// The menu of a row says what it copies. Of a password that isn't shown it doesn't copy what stands in its place.
#[test]
fn a_menu_says_what_it_copies() {
    let variable = |name: &str, value: &str, mine: bool, secret: bool| json!({"name": name, "value": value, "mine": mine, "secret": secret});
    let rows = vec![
        variable("EDITOR", "nvim", true, false),
        variable("MY_TOKEN", "a`b`c", true, true),
        variable("GITHUB_TOKEN", "", false, true),
    ];
    for (name, says, copied) in [
        ("EDITOR", "Copy value", "nvim"),
        ("MY_TOKEN", "Copy value for 1 minute", "a`b`c"),
        ("GITHUB_TOKEN", "Copy name", "GITHUB_TOKEN"),
    ] {
        let (mut rt, clipboard) = window(Hub::Environment, (1040.0, 900.0));
        rt.state.metrics.put(Metric::EnvironmentVariables, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        right_click(&mut rt, &format!("list environment.variables {name}"));
        let all = can(&rt);
        assert!(!all.iter().any(|does| does == "Copy details"), "{name}: {all:?}");
        let last = all.iter().rfind(|does| does.starts_with("Copy")).unwrap();
        assert_eq!(last, says, "{name}: {all:?}");
        let at = offered(&rt).iter().position(|(does, _)| does == says).unwrap();
        press(&mut rt, &format!("offer-{at}"));
        assert_eq!(held(&clipboard), copied);
        assert_eq!(is_left(&mut rt, &clipboard), name != "MY_TOKEN", "{name}");
        // And with the button of the row.
        if name != "GITHUB_TOKEN" {
            press(&mut rt, &format!("list environment.variables {name} copy"));
            assert_eq!(held(&clipboard), copied);
            assert_eq!(is_left(&mut rt, &clipboard), name != "MY_TOKEN", "{name}");
            let told = rt.elements().iter().any(|e| e.label.as_deref() == Some("MY_TOKEN copied for 1 minute"));
            assert_eq!(told, name == "MY_TOKEN");
        }
    }
}

/// Whether what was copied stays on the clipboard. What may be a password or key goes after a while, and is kept out
/// of the history of the clipboard.
fn is_left(rt: &mut Runtime<AppState>, clipboard: &MemoryClipboard) -> bool {
    rt.update(|_, tx| tx.clear_secret_clipboard());
    rt.frame(0.0);
    !held(clipboard).is_empty()
}

/// A value or a message is copied whole, or the part of it that was selected.
#[test]
fn a_text_can_be_copied_with_the_mouse() {
    let (mut rt, clipboard) = window(Hub::Network, (1040.0, 2400.0));
    let address = Metric::NetworkAddress;
    rt.state.metrics.put(address, single(State::Ok, Value::Text("two words".into())));
    // In a row that holds what was tried, its words kept on one line with other spaces.
    rt.state.metrics.fail(Metric::NetworkDns.name(), "the change of this was not allowed by it".into());
    rt.invalidate();
    settle(&mut rt);
    right_click(&mut rt, "network.address value");
    assert_eq!(can(&rt), ["Copy"]);
    press(&mut rt, "offer-0");
    assert_eq!(held(&clipboard), "two words");
    assert!(rt.state.menu.context.is_none());

    // A word of it, by a double click.
    let (x, y) = rt.find("network.address value").unwrap();
    let left = rect_of(&rt, "/network.address value")[0] + 4.0;
    rt.pointer_down(x, y - 400.0);
    rt.pointer_up(x, y - 400.0);
    settle(&mut rt);
    for _ in 0..2 {
        rt.pointer_down(left, y);
        rt.pointer_up(left, y);
        rt.frame(1.0 / 60.0);
    }
    right_click(&mut rt, "network.address value");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!((held(&clipboard).as_str(), rt.state.menu.context.is_none()), ("two", true));

    right_click(&mut rt, &format!("{} outcome", Metric::NetworkDns.name()));
    press(&mut rt, "offer-0");
    assert_eq!(held(&clipboard), "The change of this was not allowed by it.");

    // Escape and a press beside it close it, and change nothing.
    for by_key in [true, false] {
        right_click(&mut rt, "network.address value");
        assert!(rt.state.menu.context.is_some());
        if by_key {
            key(&mut rt, Key::Escape);
        } else {
            rt.pointer_down(10.0, 2390.0);
            rt.pointer_up(10.0, 2390.0);
        }
        settle(&mut rt);
        assert!(rt.state.menu.context.is_none() && rt.state.active_hub == Hub::Network);
    }
}

/// Any entry of a list, by its name or by what stands below it. The row that the menu is about is lit.
#[test]
fn an_entry_of_a_list_can_be_copied() {
    let (mut rt, clipboard) = window(Hub::Software, (1040.0, 900.0));
    let long = "a-package-with-a-name-that-is-much-too-long-to-be-shown-in-full-beside-its-version-and-its-size-here";
    let row =
        |name: &str, about: &str| json!({"name": name, "version": "1", "about": about, "size": 1.0, "source": "x"});
    let rows = [row(long, "What it is for"), row("silent", "")];
    let read = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    rt.state.metrics.put(Metric::SoftwarePackages, read);
    rt.invalidate();
    settle(&mut rt);
    let key = format!("list software.packages {long}");
    let fill = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with(&format!("/{key}"))).expect("no row").fill
    };
    let plain = fill(&rt);
    right_click(&mut rt, &key);
    assert_eq!(can(&rt), ["Copy name", "Copy details", "Remove"]);
    press(&mut rt, "offer-0");
    assert_eq!(held(&clipboard), long);
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_eq!(fill(&rt), plain);

    right_click(&mut rt, &key);
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_ne!(fill(&rt), plain, "nothing shows which one it is about");
    crate::key(&mut rt, Key::Down);
    crate::key(&mut rt, Key::Down);
    crate::key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(held(&clipboard), "What it is for");

    right_click(&mut rt, "list software.packages silent");
    assert_eq!(can(&rt), ["Copy name", "Remove"], "there is nothing below it");
}

/// Of a program that crashed the path is copied, and not when that was.
#[test]
fn the_path_of_a_crashed_program_is_copied_alone() {
    let (mut rt, clipboard) = window(Hub::Diagnostics, (1040.0, 3000.0));
    let rows = vec![json!({"name": "paint", "path": "/opt/my paint", "times": 2.0, "notify": true, "last": 1000.0})];
    rt.state.metrics.put(Metric::DiagnosticsCrashes, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    right_click(&mut rt, "list diagnostics.crashes paint");
    let at = can(&rt).iter().position(|does| does == "Copy path").unwrap();
    press(&mut rt, &format!("offer-{at}"));
    assert_eq!(held(&clipboard), "/opt/my paint");
}

/// A row that shows a value lets it be copied wherever it is right-clicked, also where a button is beside it.
#[test]
fn the_value_of_a_row_can_be_copied_from_all_of_it() {
    let rows = [
        (Hub::Network, "network.address", "Copy value"),
        (Hub::System, "system.hostname", "Copy value"),
        (Hub::System, "system.uptime", "Copy value"),
        (Hub::Capture, "capture.screenshot_folder", "Copy path"),
    ];
    for (hub, key, does) in rows {
        let (mut rt, clipboard) = window(hub, (1040.0, 2000.0));
        let metric = Metric::from_name(key).unwrap();
        let value = rt.state.metrics.value(metric).cloned().unwrap();
        right_click(&mut rt, key);
        assert_eq!(can(&rt), [does], "{key}");
        press(&mut rt, "offer-0");
        let said = plain(&atmos::pages::write(metric, &value));
        let path = rt.state.metrics.text(metric).unwrap_or_default();
        assert!([said.as_str(), path].contains(&held(&clipboard).as_str()), "{key}: {}", held(&clipboard));
        assert!(rt.state.overlay.is_none() && rt.state.menu.context.is_none());

        // With nothing to copy there is no menu.
        rt.state
            .metrics
            .put(metric, serde_json::from_value(json!({"state": "unavailable", "reason": "none"})).unwrap());
        rt.invalidate();
        settle(&mut rt);
        if rt.find(key).is_some() {
            right_click(&mut rt, key);
            assert!(!can(&rt).contains(&does.to_string()), "{key}");
        }
    }
}

/// However little of it there is room for, the whole command is copied, by a button that says what it copies.
#[test]
fn the_command_to_sign_in_is_copied_whole() {
    let command = "ssh -p 22022 somebody.with.a.long.name@192.168.100.215";
    for size in [(1040.0, 900.0), (480.0, 900.0)] {
        let (mut rt, clipboard) = window(Hub::Security, size);
        rt.state.metrics.put(Metric::SecuritySshCommand, single(State::Ok, Value::Text(command.into())));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rect_of(&rt, "/security.ssh_command")[3], 44.0);
        let button = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("security.ssh_command copy"));
        assert_eq!(button.unwrap().label.as_deref(), Some("Copy SSH sign-in command"));
        press(&mut rt, "security.ssh_command copy");
        assert_eq!(held(&clipboard), command);
    }
}

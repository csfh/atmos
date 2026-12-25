//! The list of the environment variables.

use crate::{app, asked, key, machine, press, reading, rect_of, settle, spoken, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// What programs and shells keep for themselves is not what anybody looks for.
#[test]
fn internal_variables_come_last() {
    let row = |name: &str, mine: bool| json!({"name": name, "value": "1", "mine": mine, "secret": false});
    let rows =
        vec![row("_", false), row("__MISE_EXE", false), row("EDITOR", false), row("PATH", false), row("_MINE", true)];
    let mut s = machine(Hub::Environment);
    s.metrics.put(Metric::EnvironmentVariables, Reading { rows, ..reading(State::Ok, []) });
    let entries = atmos::pages::list_of(Hub::Environment, "list environment.variables").unwrap().entries(&s);
    let names: Vec<_> = entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(names, ["_MINE", "EDITOR", "PATH", "_", "__MISE_EXE"]);
}

/// Where the variables come from is told above them, as only some can be changed here. A search needs no headings,
/// and neither does a list of variables that all come from the same place.
#[test]
fn variables_have_a_heading_for_where_they_come_from() {
    let row = |name: &str, mine: bool, file: Option<&str>| json!({"name": name, "value": "1", "mine": mine, "secret": false, "file": file});
    let mut rows = vec![
        row("PATH", false, None),
        row("EDITOR", false, Some("~/.config/uwsm/default")),
        row("MODE", true, None),
        row("LANG", false, None),
    ];
    // Fewer than these can't be searched.
    rows.extend((1..=8).map(|n| row(&format!("XKB_{n}"), false, None)));
    let shown = |rows: &[serde_json::Value], query: &str| {
        let mut s = machine(Hub::Environment);
        s.metrics.put(Metric::EnvironmentVariables, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
        *s.field("list environment.variables") = rune::TextEdit::new(query);
        let rt = app(s, (560.0, 1200.0));
        let list = rt.elements().into_iter().filter(|e| e.path.contains("list environment.variables "));
        list.filter_map(|e| e.text).map(|text| crate::plain(&text)).collect::<Vec<_>>()
    };
    let headings = ["Added variables", "Variables from settings files", "Other variables"];
    let told = shown(&rows, "");
    let of: Vec<_> = told.iter().filter(|text| headings.contains(&text.as_str())).collect();
    assert_eq!(of, headings, "{told:?}");
    let found = shown(&rows, "mod");
    assert!(found.iter().any(|text| text == "MODE") && !found.iter().any(|text| text == "PATH"), "{found:?}");
    assert!(!found.iter().any(|text| headings.contains(&text.as_str())));
    let same = [rows[0].clone(), rows[3].clone()];
    assert!(!shown(&same, "").iter().any(|text| headings.contains(&text.as_str())));
}

/// A variable of any length can be copied whole. Neither its tooltip nor the question before it is replaced
/// covers the window with it.
#[test]
fn a_long_variable_is_copied_whole() {
    let long = "/usr/a-folder/bin:".repeat(300);
    let mut s = machine(Hub::Environment);
    let rows = json!([
        {"mine": true, "secret": false, "name": "EDITOR", "value": "nvim"},
        {"mine": false, "secret": false, "name": "EMPTY", "value": ""},
        {"mine": false, "secret": false, "name": "PATH", "value": long},
    ]);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (560.0, 900.0));
    let (copy, named) = ("list environment.variables PATH copy", |rt: &Runtime<AppState>, name: &str| {
        spoken(rt).iter().any(|(node, _)| node["role"] == "button" && node["name"] == name)
    });
    assert!(rt.find("list environment.variables EMPTY copy").is_none(), "there is nothing to copy");
    assert!(named(&rt, "Copy: PATH") && named(&rt, "Copy: EDITOR"));
    // They are below each other, whatever else is in the row.
    let right = |rt: &Runtime<AppState>, name: &str| {
        let [x, _, w, _] = rect_of(rt, &format!("/list environment.variables {name} copy"));
        x + w
    };
    assert_eq!(right(&rt, "PATH"), right(&rt, "EDITOR"));
    let before = rect_of(&rt, "/list environment.variables PATH hint");
    press(&mut rt, copy);
    assert_eq!(rt.copy_request.take().map(|copy| copy.content().text().to_string()), Some(long.clone()));
    assert!(named(&rt, "PATH copied"));
    assert_eq!(rect_of(&rt, "/list environment.variables PATH hint"), before, "it moved");

    let [x, y, w, h] = before;
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    let [_, _, _, high] = rect_of(&rt, "/tip");
    assert!(high > 100.0 && high < 220.0, "{high}");

    press(&mut rt, "environment.set button");
    write(&mut rt, "PATH");
    let said = texts(&rt).into_iter().find(|t| t.starts_with("This replaces")).unwrap();
    assert!(said.ends_with("…”.") && said.chars().count() < 150, "{said}");
}

/// A tooltip of two lines has them about equally long, and is no wider than they need.
#[test]
fn a_tooltip_is_as_wide_as_its_lines() {
    let about = "Reads the sensors of this machine for other programs";
    let mut s = machine(Hub::Services);
    let row = json!({"name": "reader.service", "about": about, "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: vec![row], ..reading(State::Ok, []) });
    let mut rt = app(s, (560.0, 900.0));
    let line = rt.elements().into_iter().find(|e| e.path.ends_with("reader.service hint")).unwrap().rect;
    rt.pointer_move(line[0] + 20.0, line[1] + line[3] / 2.0);
    settle(&mut rt);
    let (tip, words) = (rect_of(&rt, "/tip"), rect_of(&rt, "/tip/what"));
    let whole = rune::text::advance(about, atmos::theme::type_::HINT);
    assert!(words[3] > 30.0 && words[3] < 34.0, "{words:?} isn't two lines");
    assert!(words[2] > whole / 2.0 && words[2] < whole * 0.65, "{words:?} for {whole}");
    assert!((tip[2] - words[2] - 16.0).abs() < 2.0, "{tip:?} around {words:?}");
}

/// What someone set comes before the hundreds of variables that programs set: first in Atmos, where it can be
/// changed, then in a file of their own, which is named and opens.
#[test]
fn a_variable_says_which_file_sets_it() {
    let row = |name: &str, mine: bool, file: Option<&str>| json!({"name": name, "value": "x", "mine": mine, "secret": false, "file": file});
    let file = "~/.config/uwsm/env.d/50-drm-devices.conf";
    let rows = [row("A", false, None), row("EDITOR", false, Some(file)), row("MINE", true, None)];
    for size in [(1040.0, 900.0), (560.0, 900.0)] {
        let mut s = machine(Hub::Environment);
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
        let mut rt = app(s, size);
        let [a, editor, mine] =
            ["A", "EDITOR", "MINE"].map(|name| rect_of(&rt, &format!("/list environment.variables {name}")));
        assert!(mine[1] < editor[1] && editor[1] < a[1], "{size:?}: {mine:?} {editor:?} {a:?}");
        assert_eq!((editor[3], mine[3]), (a[3], a[3]), "{size:?}");
        // Of a long path the end, which names the file.
        let shown = texts(&rt).into_iter().find(|t| t.ends_with("/50-drm-devices.conf")).unwrap();
        assert!(shown.starts_with("…/") && file.ends_with(shown.trim_start_matches('…')), "{size:?}: {shown}");
        press(&mut rt, "list environment.variables EDITOR button 0");
        let call = asked(&mut rt).to_string();
        assert!(call.contains("environment.edit") && call.contains("EDITOR"), "{call}");
    }
}

/// The value of a variable is read letter by letter, whatever is in it. In the letters of the page, so many
/// narrow ones would fit, and all of them told by a tooltip when they don't.
#[test]
fn variables_are_in_code_letters() {
    let tells = |letters: usize| {
        let value = "i".repeat(letters);
        let row = json!({"name": "NARROW", "value": value, "mine": true, "secret": false});
        let mut s = machine(Hub::Environment);
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap();
        s.metrics.put(Metric::EnvironmentVariables, table);
        let mut rt = app(s, (560.0, 900.0));
        let [x, y, _, h] = rect_of(&rt, "/list environment.variables NARROW hint");
        rt.pointer_move(x + 20.0, y + h / 2.0);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let tip = rt.elements().into_iter().find(|e| e.path.ends_with("/tip/what") && e.text.as_ref() == Some(&value));
        tip.map(|tip| tip.rect[3])
    };
    assert_eq!(tells(12), None);
    // The tooltip is in the same letters, of which it takes two lines.
    let high = tells(60).unwrap();
    assert!(high > 30.0, "{high}");
}

/// A window can be seen by others and photographed. What may be a password is neither in the list, nor in what
/// is asked before it is replaced, nor in what is said once it is taken back.
#[test]
fn a_secret_variable_is_not_shown() {
    let rows = json!([
        {"mine": true, "secret": true, "name": "API_KEY", "value": "hunter2"},
        {"mine": true, "secret": false, "name": "EDITOR", "value": "nvim"},
        {"mine": false, "secret": true, "name": "GITHUB_TOKEN", "value": ""},
    ]);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    let mut s = machine(Hub::Environment);
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let hides = |rt: &Runtime<AppState>| {
        let said = rt.accessibility_json().to_string() + &texts(rt).join("\n");
        assert!(!said.contains("hunter2"), "{said}");
    };
    let sent = |rt: &mut Runtime<AppState>, value: &str| {
        let value = json!({"name": "API_KEY", "value": value});
        assert_eq!(crate::asked(rt), json!({"op": "actions.run", "key": "environment.set", "value": value}));
    };
    let hidden = "Hidden, may be a password or key";
    assert_eq!(texts(&rt).iter().filter(|text| *text == hidden).count(), 2);
    hides(&rt);
    // It can be copied where Atmos knows it.
    assert!(rt.find("list environment.variables API_KEY copy").is_some());
    assert!(rt.find("list environment.variables GITHUB_TOKEN copy").is_none());

    // Adding one that is there tells that it is replaced, but not what.
    press(&mut rt, "environment.set button");
    write(&mut rt, "API_KEY");
    hides(&rt);
    assert!(texts(&rt).iter().any(|text| text.starts_with("This replaces the current value")));
    // What is typed for it is dots, also what was there before the name said so.
    let secure = |rt: &Runtime<AppState>| rt.state.fields["dialog-value"].is_secure();
    assert!(secure(&rt) && rt.find("dialog-value-reveal").is_some());
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(!secure(&rt) && rt.find("dialog-value-reveal").is_none());
    key(&mut rt, Key::Tab);
    write(&mut rt, "hunter2");
    assert!(texts(&rt).iter().any(|text| text == "hunter2"));
    press(&mut rt, "dialog-name");
    key(&mut rt, Key::End);
    write(&mut rt, "Y");
    settle(&mut rt);
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-value")), ("API_KEY", "hunter2"));
    hides(&rt);
    key(&mut rt, Key::Escape);

    // Changing it begins with what it is, as dots. The space that a key was copied with is no part of it.
    press(&mut rt, "list environment.variables API_KEY button 0");
    hides(&rt);
    write(&mut rt, "swordfish ");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, "swordfish");
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "take-back");
    sent(&mut rt, "hunter2");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.tell(1.0);
    rt.invalidate();
    settle(&mut rt);
    hides(&rt);
    assert!(texts(&rt).iter().any(|text| text == "API_KEY is set again"), "{:?}", texts(&rt));
}

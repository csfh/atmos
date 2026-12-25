//! When there is something to choose.

use crate::{app, asked, machine, press, reading, settle, texts, with_another_display};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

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

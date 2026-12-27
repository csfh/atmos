//! What needs attention.

use crate::{app, asked, machine, press, problem, reading, rect_of, settle, texts};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Something wrong leads to where it can be dealt with: its list, searched for it when that is long.
#[test]
fn a_problem_leads_to_its_page() {
    let open = |key: &str| {
        let s = machine(Hub::Sentinel);
        let service = |i: usize| json!({"name": if i == 30 { "sys-bad.service".into() } else { format!("fine-{i}.service") }, "title": if i == 30 { "sys-bad".into() } else { format!("fine-{i}") }, "about": "", "state": "running", "running": true, "failed": i == 30, "at_start": true, "can_enable": true});
        let rows: Vec<_> = (0..40).map(service).collect();
        let mut rt = app(s, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, &format!("list diagnostics.problems {key} show"));
        settle(&mut rt);
        // atmosd answers what the page asks for as it opens.
        rt.state.metrics.put(Metric::ServicesSystem, Reading { rows, ..reading(State::Ok, []) });
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let rt = open("services.system sys-bad.service");
    assert_eq!(rt.state.active_hub, Hub::Services);
    assert_eq!(rt.state.typed("list services.system"), "sys-bad");
    assert!(texts(&rt).contains(&"1 of 40".into()) && !texts(&rt).contains(&"fine-1".into()));
    let rt = open("disk sda");
    assert_eq!((rt.state.active_hub, rt.state.arrival.sought.as_deref()), (Hub::Disks, Some("list disks.drives sda")));

    // The rows are like those of other lists, and no reason is cut off.
    let mut s = machine(Hub::Sentinel);
    let rows = vec![problem("Hyprland 1", "a long line ".repeat(40).trim())];
    s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    let rt = app(s, (700.0, 900.0));
    let (name, why) = (rect_of(&rt, "Hyprland 1/labels/title"), rect_of(&rt, "/reason"));
    assert!((why[1] - name[1] - name[3] - 2.0).abs() < 1.0 && why[3] > 60.0, "{name:?} {why:?}");
    assert!(rt.find("list diagnostics.problems Hyprland 1 show").is_none());
}

/// A problem that is known can be ignored: it stays in the list, quietly and last, but no longer
/// counts in the sidebar. atmosd knows which are.
#[test]
fn a_known_problem_can_be_ignored() {
    let put = |s: &mut AppState, ignored: bool| {
        let mut full = problem("disk /data", "96% full");
        full["ignored"] = json!(ignored);
        let rows = vec![full, problem("services.user backup.service", "This service failed")];
        s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    };
    let count = |rt: &Runtime<AppState>| atmos::pages::troubles(&rt.state);
    let top = |rt: &Runtime<AppState>, words: &str| {
        let all = rt.elements();
        all.into_iter().find(|e| e.text.as_deref() == Some(words)).unwrap_or_else(|| panic!("no {words}")).rect[1]
    };
    let ignore =
        |on: bool| json!({"op": "actions.run", "key": "diagnostics.ignore", "value": {"name": "disk /data", "on": on}});
    let mut s = machine(Hub::Sentinel);
    put(&mut s, false);
    let mut rt = app(s, (1040.0, 900.0));
    assert_eq!(count(&rt), 2);
    assert!(top(&rt, "96% full") < top(&rt, "This service failed"));

    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(asked(&mut rt), ignore(true));
    rt.state.metrics.answer(1_000_001, Ok(Default::default()));
    put(&mut rt.state, true);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(count(&rt), 1);
    // Not under the pointer, where a second press would ignore the next one.
    assert!(top(&rt, "96% full") < top(&rt, "This service failed"));
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert!(top(&rt, "96% full") > top(&rt, "This service failed"));
    assert!(texts(&rt).iter().any(|t| t == "Stop ignoring"));
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(asked(&mut rt), ignore(false));
}

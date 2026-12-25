//! What needs attention.

use crate::{app, machine, press, reading, rect_of, settle, texts};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Something wrong leads to where it can be dealt with: its list, searched for it when that is long.
#[test]
fn a_problem_leads_to_its_page() {
    let open = |key: &str| {
        let s = machine(Hub::Sentinel);
        let service = |i: usize| json!({"name": if i == 30 { "sys-bad.service".into() } else { format!("fine-{i}.service") }, "about": "", "state": "running", "running": true, "failed": i == 30, "at_start": true, "can_enable": true});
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
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Disks, Some("list disks.drives sda")));

    // The rows are like those of other lists, and no reason is cut off.
    let mut s = machine(Hub::Sentinel);
    let rows = vec![json!({"name": "Hyprland 1", "reason": "a long line ".repeat(40).trim()})];
    s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    let rt = app(s, (700.0, 900.0));
    let (name, why) = (rect_of(&rt, "Hyprland 1/labels/title"), rect_of(&rt, "/reason"));
    assert!((why[1] - name[1] - name[3] - 2.0).abs() < 1.0 && why[3] > 60.0, "{name:?} {why:?}");
    assert!(rt.find("list diagnostics.problems Hyprland 1 show").is_none());
}

/// A problem that is known can be ignored: it stays in the list, quietly and last, but no longer
/// counts in the sidebar. It does again once something else is wrong with the same thing.
#[test]
fn a_known_problem_can_be_ignored() {
    let problems = |s: &mut AppState, all: &[(&str, &str)]| {
        let rows = all.iter().map(|(name, reason)| json!({"name": name, "reason": reason})).collect();
        s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    };
    let count = |rt: &Runtime<AppState>| atmos::pages::troubles(&rt.state);
    let top = |rt: &Runtime<AppState>, words: &str| {
        let all = rt.elements();
        all.into_iter().find(|e| e.text.as_deref() == Some(words)).unwrap_or_else(|| panic!("no {words}")).rect[1]
    };
    let mut s = machine(Hub::Sentinel);
    problems(&mut s, &[("disk /data", "96 % full"), ("services.user backup.service", "This service failed")]);
    let mut rt = app(s, (1040.0, 900.0));
    assert_eq!(count(&rt), 2);
    assert!(top(&rt, "96% full") < top(&rt, "This service failed"));

    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(count(&rt), 1);
    // Not under the pointer, where a second press would ignore the next one.
    assert!(top(&rt, "96% full") < top(&rt, "This service failed"));
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert!(top(&rt, "96% full") > top(&rt, "This service failed"));
    assert!(texts(&rt).iter().any(|t| t == "Stop ignoring"));

    // Only fuller, and then something else.
    problems(&mut rt.state, &[("disk /data", "97 % full")]);
    assert_eq!(count(&rt), 0);
    problems(&mut rt.state, &[("disk /data", "Can only be read")]);
    assert_eq!(count(&rt), 1);

    problems(&mut rt.state, &[("disk /data", "97 % full")]);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(count(&rt), 1);

    // It has become worse since it was ignored.
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    assert_eq!(count(&rt), 0);
    problems(&mut rt.state, &[("disk /data", "99 % full")]);
    assert_eq!(count(&rt), 1);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    problems(&mut rt.state, &[("disk /data", "100 % full")]);
    assert_eq!(count(&rt), 0);
    // Counting it again counts all of that.
    problems(&mut rt.state, &[("disk /data", "97 % full")]);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems disk ∕data button 0");
    problems(&mut rt.state, &[("disk /data", "99 % full")]);
    assert_eq!(count(&rt), 1);

    // A complaint about the configuration stays ignored when another comes before it, and the same
    // one about another line isn't.
    problems(&mut rt.state, &[("Hyprland 1", "input.lua:12: no such option")]);
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "list diagnostics.problems Hyprland 1 button 0");
    assert_eq!(count(&rt), 0);
    let two = [("Hyprland 1", "input.lua:4: no such option"), ("Hyprland 2", "input.lua:12: no such option")];
    problems(&mut rt.state, &two);
    assert_eq!(count(&rt), 1);
}

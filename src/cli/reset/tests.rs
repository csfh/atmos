use std::path::Path;
use std::process::Command;

use serde_json::json;

use super::Rooted;
use super::marks::unmarked;
use super::settings::undoing;
use crate::pages::ControlChanged;

#[test]
fn only_marked_blocks_are_taken_out() {
    let out = |text: &str| unmarked(Path::new("f"), text);
    let (rest, names) =
        out("a\n\n-- atmos:look begin\nx\n-- atmos:look end\n\nb\n\n\nc\n# atmos:env begin\ny\n# atmos:env end\n")
            .unwrap();
    assert_eq!((rest.as_str(), names), ("a\n\nb\n\n\nc\n", vec!["look".to_string(), "env".into()]));
    // Mentions of Atmos that aren't marks, and a file without a last newline, stay as they are.
    let own = "-- see atmos:look begin\nlocal atmos = 1  \n\n\n-- atmos:look end";
    assert_eq!(out(own).unwrap(), (own.to_string(), vec![]));
    assert_eq!(out("-- atmos:look begin\nx\n-- atmos:look end").unwrap().0, "");
    let lines = "-- Settings changed in Atmos.\nhl.config({ a = 1 }) -- atmos:general.a\nmine() -- see atmos:a\n";
    let (rest, names) = out(lines).unwrap();
    assert_eq!(
        (rest.as_str(), names),
        ("-- Settings changed in Atmos.\nmine() -- see atmos:a\n", vec!["general.a".into()])
    );
    for open in ["a\n-- atmos:look begin\nmine\n", "-- atmos:look begin\n-- atmos:input end\n"] {
        assert!(out(open).unwrap_err().contains("no matching end"));
    }
}

#[test]
fn what_needs_a_password_is_undone_in_one_go() {
    let script = |undo: &'static str| Rooted { path: "", holds: &[], runs: &[], undo };
    let run = |all: &[&Rooted]| Command::new("sh").args(["-c", &undoing(all)]).output().unwrap();
    let out = run(&[&script("echo one && false"), &script("echo two")]);
    assert_eq!((String::from_utf8(out.stdout).unwrap().as_str(), out.status.code()), ("one\ntwo\n", Some(1)));
    assert!(run(&[&script("true")]).status.success());
}

/// A device goes back only from what Atmos made it, and one that is gone is told of.
#[test]
fn a_device_is_set_back_as_it_was() {
    let changed = |now: &str| -> ControlChanged {
        let row = json!({"name": "camera.set", "of": "BRIO, zoom", "was": "100%", "now": now, "back": r#"{"id":"a zoom","to":"100"}"#});
        serde_json::from_value(row).unwrap()
    };
    let is = |value: &str| {
        let row = json!({"id": "a zoom", "device": "a", "title": "BRIO", "control": "zoom", "label": "Zoom", "kind": "level", "value": value, "low": 100.0, "high": 500.0, "step": 1.0, "unit": "%", "trial": false});
        [row]
    };
    let (what, call, trial) = changed("150%").back(&is("150")).unwrap().unwrap();
    assert_eq!((what.as_str(), trial), ("set the zoom of BRIO back from 150% to 100%", false));
    assert_eq!(call.request()["value"], json!({"id": "a zoom", "to": "100"}));
    assert!(changed("150%").back(&is("300")).is_none(), "somebody else has set it since");
    assert!(changed("150%").back(&is("100")).is_none(), "it is as it was");
    let gone = changed("150%").back(&[]).unwrap().unwrap_err();
    assert_eq!(gone, "The zoom of BRIO is not there, so it can't be set back to 100%.");
}

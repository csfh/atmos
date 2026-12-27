//! What the list of changes says, and what a reset would do.

use super::super::*;
use crate::hub::Hub;
use crate::metrics::{Action, AtmosChangesRow, Metric, Turn};
use crate::pages::{Does, Entry, Mark};
use crate::state::AppState;
use serde_json::{Value as Json, json};

/// As atmosd lists it. An empty text is one that it leaves out.
fn row(id: usize, name: &str, of: &str, was: &str, now: &str) -> Json {
    let mut row = json!({"id": id.to_string(), "at": 1e12 - id as f64, "name": name});
    for (column, value) in [("of", of), ("was", was), ("now", now)] {
        if !value.is_empty() {
            row[column] = json!(value);
        }
    }
    row
}

fn listed(rows: impl Into<Json>) -> AppState {
    let mut s = AppState::default();
    put(&mut s, Metric::AtmosChanges, rows);
    s
}

fn put(s: &mut AppState, metric: Metric, rows: impl Into<Json>) {
    let rows: Json = rows.into();
    s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
}

/// atmosd knows what can be undone and what can be made again, and what was.
#[test]
fn a_change_offers_what_can_be_done_with_it() {
    let mut rows = [
        row(1, "windows.gaps_in", "", "8", "5"),
        row(2, "windows.gaps_in", "", "5", "8"),
        row(3, "windows.blur", "", "true", "false"),
    ];
    rows[0]["undo"] = json!(true);
    rows[2]["redo"] = json!(true);
    rows[2]["undone"] = json!(true);
    let turns = |e: &Entry| match e.buttons.as_slice() {
        [] => None,
        [one] => match &one.does {
            Does::Turn(turn, change) => Some((*turn, change.id.clone())),
            _ => panic!("{}", one.label),
        },
        _ => panic!("{} has several buttons", e.key),
    };
    let all: Vec<_> = changes(&listed(rows.to_vec())).iter().map(|e| (e.detail.clone(), turns(e))).collect();
    let want = [
        ("8 px → 5 px", Some((Turn::Undo, "1"))),
        ("5 px → 8 px", None),
        ("On → Off · undone", Some((Turn::Redo, "3"))),
    ];
    assert_eq!(all, want.map(|(detail, turn)| (detail.to_string(), turn.map(|(turn, id)| (turn, id.to_string())))));
}

/// What was chosen goes by the name that atmosd has for it, whether it is still there or not.
#[test]
fn what_is_gone_keeps_its_name() {
    let mut one = row(1, "audio.output", "", "usb-1", "pci-2");
    one["was_called"] = json!("Headset");
    one["now_called"] = json!("Speakers");
    assert_eq!(changes(&listed(vec![one]))[0].detail, "Headset → Speakers");
}

/// With what atmosd calls these values.
fn called(mut row: Json, was: &str, now: &str) -> Json {
    (row["was_called"], row["now_called"]) = (json!(was), json!(now));
    row
}

#[test]
fn changes_are_told_in_the_words_of_the_pages() {
    let s = listed(vec![
        row(1, "audio.volume", "", "40", "55"),
        row(2, "idle.lock", "", "600", "300"),
        row(3, "services.stop", "dbus-broker.service (system)", "", ""),
        row(4, "services.enable", "app-print\\x2dapplet@autostart.service (user)", "", ""),
        row(5, "agents.connect", "Grok", "On", "Off"),
        row(6, "hooks.set", "font-set.d/20-show.sh", "Off", "On"),
        row(7, "camera.set", "Integrated Camera, zoom", "100%", "150%"),
        called(
            row(8, "displays.set_mode", "Dell", "3840x2160@60", "1920x1080@60"),
            "3840 × 2160 at 60 Hz",
            "1920 × 1080 at 60 Hz",
        ),
        row(9, "displays.set_mode", "Dell", "3840x2160@60", "3840x2160@30"),
        called(row(10, "displays.set_rotation", "Dell", "0", "90"), "None", "90°"),
        row(11, "diagnostics.ignore", "services.user a.service", "Off", "On"),
        row(12, "gone.setting", "", "1", "2"),
        row(13, "atmos.favorites", "", "sound", "sound bar"),
        row(14, "atmos.compact_sidebar", "", "false", "true"),
        row(15, "atmos.chart_span", "", "day", "month"),
        row(16, "atmos.list_orders", "", "gone.table 1", "system.processes 1, services.user 2"),
    ]);
    let all = changes(&s);
    let said: Vec<_> = all.iter().map(|e| (e.title.as_str(), e.detail.as_str())).collect();
    let want = [
        ("Sound: Volume", "40% → 55%"),
        ("Idle: Lock the screen after", "10 min → 5 min"),
        ("Services: Stopped", "dbus-broker · system service"),
        ("Services: Starts automatically", "print-applet · your service"),
        ("Agentic: Connected", "Grok: On → Off"),
        ("Hooks: Script enabled", "Show: Off → On"),
        ("Camera: Zoom", "Integrated Camera: 100% → 150%"),
        ("Displays: Resolution", "Dell: 3840 × 2160 at 60 Hz → 1920 × 1080 at 60 Hz"),
        ("Displays: Refresh rate", "Dell: 60 Hz → 30 Hz"),
        ("Displays: Rotation", "Dell: None → 90°"),
        ("Diagnostics: Problem ignored", "a: Off → On"),
        ("Changes: Gone setting", "1 → 2"),
        ("Favorites: Pages", "Sound → Sound, Bar"),
        ("Home: Compact sidebar", "Off → On"),
        ("Monitor: Time range", "Day → Month"),
        ("Home: Sorted lists", "None → Monitor by memory, Services by starts at login"),
    ];
    assert_eq!(said, want);
    let page = |i: usize| all[i].mark.clone().unwrap();
    assert_eq!((page(0), page(2)), (Mark::Page(Hub::Sound), Mark::Page(Hub::Services)));
}

/// What a profile changed is one change of so many settings. What had no value before says so.
#[test]
fn a_change_of_several_settings_is_counted() {
    let mut night = row(1, "profiles.use", "Night", "", "");
    night["settings"] = json!("windows.border bar.size");
    let mut name = row(2, "accounts.git_name", "", "", "Ann");
    name["was"] = json!("");
    let said: Vec<_> = changes(&listed(vec![night, name])).into_iter().map(|e| (e.title, e.detail)).collect();
    let want = [("Profiles: Used", "Night: 2 settings"), ("Accounts: Git name", "Not set → Ann")];
    assert_eq!(said, want.map(|(title, detail)| (title.to_string(), detail.to_string())));
}

/// Every action that atmosd remembers has a page and a name there.
#[test]
fn all_that_atmosd_remembers_has_a_name() {
    let tried = include_str!("../../../../backend/internal/metrics/testdata/changes.txt");
    let mut remembered = 0;
    for change in tried.split("## ").filter(|change| change.contains("\nchanges: ")) {
        let name = change.split_whitespace().next().unwrap();
        assert!(Action::from_name(name).and_then(crate::pages::deed).is_some(), "{name}");
        remembered += 1;
    }
    assert!(remembered > 40, "{remembered}");
}

/// A new arrangement is told in words, while the same displays are there.
#[test]
fn an_arrangement_is_told_in_words() {
    let display = |name: &str, title: &str, x: i32, width: i32| {
        json!({
            "name": name, "title": title, "called": title, "on": true, "focused": false, "x": x, "y": 0, "width": width,
            "height": 1000, "mode": "", "modes": "", "scale": 1, "scales": "1", "rotation": "0",
        })
    };
    let arranged = |id: usize, was: &str, now: &str| row(id, "displays.arrange", "", was, now);
    let mut s = listed(vec![
        arranged(1, "DP-1=0x0 eDP-1=0x-1000", "DP-1=0x0 eDP-1=2000x0"),
        arranged(2, "DP-1=0x0 eDP-1=0x-1000", "DP-1=0x0 eDP-1=9x-1000"),
        arranged(3, "DP-1=1000x0 eDP-1=0x0", "DP-1=0x0 eDP-1=0x-1000"),
    ]);
    let both = [display("DP-1", "Dell", 0, 2000), display("eDP-1", "Built-in display", 2000, 1000)];
    put(&mut s, Metric::DisplaysConnected, both.to_vec());
    let said: Vec<_> = changes(&s).into_iter().map(|e| e.detail).collect();
    let want = [
        "Built-in display above Dell → Dell left of Built-in display",
        "Built-in display above Dell, moved along",
        "Built-in display left of Dell → Built-in display above Dell",
    ];
    assert_eq!(said, want);
}

/// What an undone change leaves behind is told by what it is now.
#[test]
fn what_was_turned_is_told() {
    let s = AppState::default();
    let said = |of: &str, was: &str, now: &str| {
        let change: AtmosChangesRow = serde_json::from_value(row(1, "network.vpn", of, was, now)).unwrap();
        let told = told(&s, (&change).into());
        [told.turned(Turn::Undo), told.turned(Turn::Redo)]
    };
    assert_eq!(said("Work", "Off", "On"), ["Back to Off", "Changed to On again"]);
    assert_eq!(said("Work", "", ""), ["Undone", "Done again"]);
}

/// A reset says what each thing goes back to, and what can't.
#[test]
fn a_reset_is_told_before_it_is_done() {
    let mut s = AppState::default();
    let plan = json!([
        {"id": "a", "name": "audio.volume", "was": "40", "now": "55", "password": true},
        {"id": "b", "name": "displays.set_scale", "of": "Dell", "was": "1", "now": "2", "was_called": "1×", "now_called": "2×", "why_not": "it isn't connected"},
        {"id": "c", "file": "/home/user/.config/hypr/atmos.lua", "does": "remove"},
    ]);
    put(&mut s, Metric::AtmosResetPlan, plan);
    let said: Vec<_> = reset_plan(&s).into_iter().map(|e| (e.title, e.detail, e.alert)).collect();
    let want = [
        ("Sound: Volume", "55% → 40% · asks for your password", false),
        ("Displays: Scale", "Dell: 2× → 1× · it isn't connected", true),
        ("/home/user/.config/hypr/atmos.lua", "Remove", false),
    ];
    assert_eq!(said, want.map(|(title, detail, alert)| (title.to_string(), detail.to_string(), alert)));
}

//! What the log says, and what it can take back.

use super::super::*;
use crate::hub::Hub;
use crate::metrics::{Action, DisplaysConnectedRow, DisplaysLightRow, Metric, Offered, Reading, State, Value};
use crate::pages::{Button, Does, Entry, Mark};
use crate::state::AppState;
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn what_was_taken_back_says_so() {
    let mut s = AppState::default();
    let row = |id: &str, name: &str, was: Option<&str>, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1e12 + 1e8 * id.parse::<f64>().unwrap()});
    let rows = [
        row("5", "windows.gaps_in", Some("8"), "5"),
        row("4", "windows.gaps_in", Some("5"), "8"),
        row("3", "windows.blur", Some("true"), "false"),
        row("2", "windows.gaps_in", Some("3"), "5"),
        row("1", "services.stop", None, "sshd.service"),
    ];
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all: Vec<_> = changes(&s).into_iter().map(|e| (e.detail, e.buttons.len())).collect();
    let want = [("8 px → 5 px", 1), ("5 px → 8 px · undone", 0), ("On → Off", 1), ("3 px → 5 px", 1), ("sshd", 0)];
    assert_eq!(all, want.map(|(detail, buttons)| (detail.to_string(), buttons)));
}

/// Something that was chosen and is gone by now is told by the name it had, and what is still there by the one it
/// has.
#[test]
fn what_is_gone_keeps_its_name_in_the_log() {
    let mut s = AppState::default();
    let rows = [
        json!({"id": "2", "name": "audio.output", "at": 2e12, "was": "usb-1", "now": "pci-2", "was_called": "Headset", "now_called": "Speakers"}),
        json!({"id": "1", "name": "audio.output", "at": 1e12, "was": "pci-2", "now": "usb-1", "was_called": "Speakers", "now_called": "Headset"}),
    ];
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all = |s: &AppState| changes(s).into_iter().map(|e| e.detail).collect::<Vec<_>>();
    assert_eq!(all(&s), ["Headset → Speakers", "Speakers → Headset · undone"]);
    let now = json!({"state": "ok", "at": 1, "values": {"": "pci-2"}, "options": [{"value": "pci-2", "label": "Desk speakers"}]});
    s.metrics.put(Metric::AudioOutput, serde_json::from_value(now).unwrap());
    assert_eq!(all(&s), ["Headset → Desk speakers · can't be undone", "Desk speakers → Headset · undone"]);
}

#[test]
fn changes_are_told_in_the_words_of_the_pages() {
    let mut s = AppState::default();
    let row = |id: usize, name: &str, was: &str, now: &str, at: u32| json!({"id": id.to_string(), "name": name, "was": was, "now": now, "at": f64::from(at) * 1000.0});
    let rows = json!([
        // A slider, step by step, and once more after a while.
        row(9, "audio.volume", "50", "55", 1003),
        row(8, "audio.volume", "45", "50", 1002),
        row(7, "audio.volume", "40", "45", 1001),
        row(6, "audio.volume", "10", "40", 500),
        // There and back again, and one that was tried after a longer look.
        row(5, "idle.lock", "600", "300", 402),
        row(4, "idle.lock", "300", "600", 401),
        row(3, "windows.blur", "false", "true", 302),
        row(2, "windows.blur", "true", "false", 301),
        row(1, "defaults.browser", "chromium", "brave-origin", 200),
        row(0, "appearance.wallpaper", "/a/1-the-sea.png", "/b/42.jpg", 100),
    ]);
    let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::AtmosChanges, rows);
    let all = changes(&s);
    let said: Vec<_> = all.iter().map(|e| (e.key.as_str(), e.detail.as_str())).collect();
    let want = [
        ("9", "40% → 55%"),
        ("6", "10% → 40% · changed since"),
        ("4", "Back to 5 min · 2 changes"),
        ("2", "Back to On · 2 changes"),
        ("1", "Chromium → Brave Origin"),
        ("0", "The Sea → 42"),
    ];
    assert_eq!(said, want);
    assert!(matches!(&all[0].buttons[0].does, Does::Set(_, Value::Number(v)) if *v == 40.0), "all of it is taken back");
    let page = |i: usize| all[i].mark.clone().unwrap();
    assert_eq!((page(0), page(4)), (Mark::Page(Hub::Sound), Mark::Page(Hub::Defaults)));
}

/// There is no way back to what isn't there any more. A clock format of one's own only isn't in the menu.
#[test]
fn what_is_gone_is_not_offered_again() {
    let shown = |metric: Metric, options: &[&str]| {
        let mut s = AppState::default();
        let row = json!({"id": "1", "name": metric.name(), "was": "old", "now": "new", "was_called": "Headset", "at": 1000.0});
        let rows = json!({"state": "ok", "at": 1, "rows": [row]});
        s.metrics.put(Metric::AtmosChanges, serde_json::from_value(rows).unwrap());
        let options: Vec<_> = options.iter().map(|value| Offered::new(*value, value.to_uppercase())).collect();
        s.metrics.put(metric, Reading { state: State::Ok, options, ..Reading::default() });
        let one = changes(&s).remove(0);
        (joined(&[&one.detail, &one.exact]), one.buttons.len())
    };
    let output = Metric::AudioOutput;
    assert_eq!(shown(output, &["new"]), ("Headset → NEW · can't be undone · Headset is no longer available".into(), 0));
    assert_eq!(shown(output, &["new", "old"]), ("OLD → NEW".into(), 1));
    assert_eq!(shown(output, &[]).1, 1, "nobody knows yet");
    assert_eq!(shown(Metric::BarClock, &["new"]).1, 1);
    let paper = shown(Metric::AppearanceWallpaper, &["new"]);
    assert_eq!(paper, ("Headset → NEW · can't be undone · Headset isn't in the current theme".into(), 0));
}

/// Who tries one theme after the other gets one row for it, which tells all of them and takes them back at once.
#[test]
fn what_was_tried_is_one_change() {
    let row = |id: usize, name: &str, was: &str, now: &str, minute: f64| json!({"id": id.to_string(), "name": name, "was": was, "now": now, "at": minute * 60_000.0, "when": "Mon"});
    let put = |rows: serde_json::Value| {
        let mut s = AppState::default();
        let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::AtmosChanges, rows);
        changes(&s)
    };
    let theme = "appearance.theme";
    let mut rows = vec![
        row(6, theme, "white", "nord", 109.0),
        row(5, theme, "lupine", "white", 106.0),
        row(4, theme, "gruvbox", "lupine", 103.0),
        // Something else between them, and a longer time.
        row(3, "windows.blur", "true", "false", 102.0),
        row(2, theme, "nord", "gruvbox", 101.0),
        row(1, theme, "lupine", "nord", 90.0),
        // Not where it went on from.
        row(0, theme, "white", "gruvbox", 89.0),
    ];
    let all = put(json!(rows));
    let said: Vec<_> = all.iter().map(|e| (e.key.as_str(), e.detail.as_str(), e.buttons.len())).collect();
    let want = [
        ("4", "Gruvbox → Nord · 3 changes", 1),
        ("3", "On → Off", 1),
        ("2", "Nord → Gruvbox · undone", 0),
        ("1", "Lupine → Nord", 1),
        ("0", "White → Gruvbox · changed since", 0),
    ];
    assert_eq!(said, want);
    assert!(matches!(&all[0].buttons[0].does, Does::Set(_, Value::Text(v)) if v == "gruvbox"));
    assert_eq!((all[0].exact.as_str(), all[1].exact.as_str()), ("Mon: Gruvbox → Lupine → White → Nord", "Mon"));
    assert!(all[0].matches("lupine"), "what was tried is found");
    // Of very many, not all are told.
    let many = (0..30).rev().map(|i| row(i, theme, &format!("t{i}"), &format!("t{}", i + 1), i as f64));
    let all = put(many.collect());
    assert_eq!((all.len(), all[0].detail.as_str()), (1, "T0 → T30 · 30 changes"));
    assert_eq!(all[0].exact, "Mon: T0 → … → T23 → T24 → T25 → T26 → T27 → T28 → T29 → T30");
    // Taken back, it is still the same row, and there is nothing left to undo.
    rows.insert(0, row(7, theme, "nord", "gruvbox", 110.0));
    let all = put(json!(rows));
    assert_eq!((all[0].key.as_str(), all[0].detail.as_str()), ("4", "Back to Gruvbox · 4 changes"));
    assert!(all[0].buttons.is_empty());
}

/// Omarchy has a menu for themes, and the volume has keys. To undo a change from before that would skip it.
#[test]
fn what_was_changed_outside_atmos_counts_too() {
    let row = |id: &str, name: &str, was: &str, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1e12, "when": "Mon"});
    let rows = json!([
        row("theme", "appearance.theme", "white", "nord"),
        row("volume", "audio.volume", "30", "50"),
        row("blur", "windows.blur", "true", "false"),
    ]);
    let told = |now: &[(Metric, Value)]| {
        let mut s = AppState::default();
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        for (metric, value) in now {
            let values = [(String::new(), value.clone())].into();
            s.metrics.put(*metric, Reading { state: State::Ok, values, ..Reading::default() });
        }
        let end = |e: &Entry| (e.key.clone(), e.detail.rsplit(" · ").next().unwrap().to_string(), e.buttons.len());
        changes(&s).iter().map(end).filter(|(_, _, buttons)| *buttons == 0).map(|(key, end, _)| (key, end)).collect()
    };
    let ends = |all: &[(&str, &str)]| all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    let none: Vec<(String, String)> = told(&[]);
    assert!(none.is_empty(), "before anything is read, the log is what there is: {none:?}");
    let as_logged = [
        (Metric::AppearanceTheme, Value::Text("nord".into())),
        (Metric::AudioVolume, Value::Number(50.2)),
        (Metric::WindowsBlur, Value::Flag(false)),
    ];
    assert_eq!(told(&as_logged), none);
    let others = [
        (Metric::AppearanceTheme, Value::Text("kanagawa".into())),
        (Metric::AudioVolume, Value::Number(80.0)),
        (Metric::WindowsBlur, Value::Flag(true)),
    ];
    assert_eq!(told(&others), ends(&[("theme", "changed since"), ("volume", "changed since"), ("blur", "undone")]));
}

/// What came after a change is undone before it, or undoing the change would skip that: step by step it goes back
/// to how it was at first.
#[test]
fn changes_are_undone_from_the_latest() {
    let hour = |n: usize| n as f64 * 3_600_000.0;
    let mut log = vec![("clear", "glassy"), ("solid", "clear"), ("glassy", "solid")];
    log.reverse();
    let mut now = "glassy".to_string();
    let mut been = Vec::new();
    // Each is logged as it is undone, like any other change.
    for _ in 0..3 {
        let mut s = AppState::default();
        let row = |(id, (was, now)): (usize, &(&str, &str))| json!({"id": id.to_string(), "name": "bar.background", "was": was, "now": now, "at": hour(id)});
        let rows: Vec<_> = log.iter().enumerate().map(row).rev().collect();
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        let all = changes(&s);
        for entry in &all {
            let told = entry.detail.ends_with("undone") || entry.detail.ends_with("changed since");
            assert_eq!(entry.buttons.is_empty(), told, "{}", entry.detail);
        }
        // The first three are what was done, below what undid them.
        let next = all.iter().filter(|e| e.key.parse::<usize>().unwrap() < 3).find(|e| !e.buttons.is_empty()).unwrap();
        let Does::Set(_, Value::Text(to)) = &next.buttons[0].does else { panic!("{}", next.detail) };
        let to: &'static str = ["glassy", "solid", "clear"].into_iter().find(|at| at == to).unwrap();
        let from: &'static str = ["glassy", "solid", "clear"].into_iter().find(|at| *at == now).unwrap();
        been.push(to);
        log.push((from, to));
        now = to.into();
    }
    assert_eq!(been, ["clear", "solid", "glassy"]);
}

/// What was changed on one of several displays can be taken back, as the settings can.
#[test]
fn changes_of_a_display_can_be_taken_back() {
    let mut s = AppState::default();
    let display = |name: &str, title: &str| {
        json!({
            "name": name, "title": title, "on": true, "mode": "3840x2160@60", "modes": "3840x2160@60 1920x1080@60",
            "scale": 2, "scales": "1 1.5 2", "rotation": "0", "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
        })
    };
    let put = |s: &mut AppState, metric, rows: serde_json::Value| {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    };
    put(
        &mut s,
        Metric::DisplaysConnected,
        json!([display("eDP-1", "Built-in"), display("DP-1", "Dell"), display("DP-2", "Dell")]),
    );
    let row = |id: i32, name: &str, now: &str, at: f64| json!({"id": id.to_string(), "name": format!("displays.set_{name}"), "now": now, "at": 1e12 + at * 1000.0});
    put(
        &mut s,
        Metric::AtmosChanges,
        json!([
            // Three steps of one slider, the middle one read a little lower than it was set.
            row(9, "brightness", "Dell (DP-2): 49% → 40%", 903.0),
            row(8, "brightness", "Dell (DP-2): 60% → 50%", 902.0),
            row(7, "brightness", "Built-in: 80% → 70%", 901.0),
            row(6, "scale", "Dell (DP-1): taken back", 800.0),
            row(5, "scale", "Dell (DP-1): 2× → 1.5×", 790.0),
            row(4, "scale", "Dell (DP-1): 1× → 2×", 600.0),
            row(3, "mode", "Built-in: 1920 × 1080 at 60 Hz → 3840 × 2160 at 60 Hz", 500.0),
            row(2, "rotation", "Built-in: 90° → 0°", 400.0),
            row(1, "scale", "Gone: 1× → 2×", 300.0),
        ]),
    );
    let all = changes(&s);
    let said: Vec<_> = all
        .iter()
        .map(|e| {
            let back = e.buttons.first().map(|button| match &button.does {
                Does::Run(call) => {
                    format!("{} {}", call.action.name(), json!(call.args.iter().cloned().collect::<BTreeMap<_, _>>()))
                }
                _ => panic!("{}", e.detail),
            });
            (e.detail.as_str(), back.unwrap_or_default())
        })
        .collect();
    let run = |name: &str, args: serde_json::Value| format!("displays.set_{name} {args}");
    let want = [
        ("Dell (DP-2): 60% → 40%", run("brightness", json!({"display": "DP-2", "brightness": 60.0}))),
        ("Built-in: 80% → 70%", run("brightness", json!({"display": "eDP-1", "brightness": 80.0}))),
        ("Dell (DP-1): taken back", String::new()),
        ("Dell (DP-1): 2× → 1.5× · undone", String::new()),
        ("Dell (DP-1): 1× → 2×", run("scale", json!({"display": "DP-1", "scale": "1"}))),
        (
            "Built-in: 1920 × 1080 at 60 Hz → 3840 × 2160 at 60 Hz",
            run("mode", json!({"display": "eDP-1", "mode": "1920x1080@60"})),
        ),
        ("Built-in: 90° → None", run("rotation", json!({"display": "eDP-1", "rotation": "90"}))),
        // It isn't connected any more.
        ("Gone: 1× → 2×", String::new()),
    ];
    assert_eq!(said, want);
}

#[test]
fn all_that_atmosd_logs_has_a_name() {
    let tried = include_str!("../../../../backend/internal/metrics/testdata/changes.txt");
    let mut logged = 0;
    for change in tried.split("## ").filter(|change| change.contains("\nlogs: ")) {
        let name = change.split_whitespace().next().unwrap();
        assert!(Action::from_name(name).and_then(crate::pages::deed).is_some(), "{name}");
        logged += 1;
    }
    assert!(logged > 20, "{logged}");

    let mut s = AppState::default();
    let rows = json!([
        {"id": "4", "name": "services.stop", "was": null, "now": "dbus-broker.service (system)", "at": 4},
        {"id": "3", "name": "services.enable", "was": null, "now": "app-print\\x2dapplet@autostart.service (user)", "at": 3},
        {"id": "2", "name": "services.stop", "was": null, "now": "app-print\\x2dapplet@autostart.service", "at": 2},
        {"id": "1", "name": "displays.arrange", "was": null, "now": "", "at": 1},
    ]);
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let all = changes(&s);
    let said: Vec<_> = all.iter().map(|e| (e.title.as_str(), e.detail.as_str(), e.buttons.len())).collect();
    let expected = [
        ("Services: Stopped", "dbus-broker · system service", 0),
        ("Services: Starts automatically", "print-applet · your service", 0),
        ("Services: Stopped", "print-applet", 0),
        ("Displays: Arrangement", "", 0),
    ];
    assert_eq!(said, expected);
    assert_eq!(all[0].mark, Some(Mark::Page(Hub::Services)));
}

#[test]
fn a_change_can_be_taken_back() {
    let mut s = AppState::default();
    let rows = json!([{"id": "1", "at": 1.0, "name": "audio.muted", "was": "false", "now": "true"}]);
    s.metrics.put(Metric::AtmosChanges, Reading { rows: rows.as_array().unwrap().clone(), ..Reading::default() });
    let row = &changes(&s)[0];
    assert_eq!((row.title.as_str(), row.detail.as_str()), ("Sound: Mute", "Off → On"));
    assert!(matches!(&row.buttons[0].does, Does::Set(Metric::AudioMuted, crate::metrics::Value::Flag(false))));
}

/// What single displays go back to, in an order that works, and only if nobody has changed them since.
#[test]
fn displays_go_back() {
    let changed = |name: &str, display: &str, was: &str, now: &str| {
        let (display, was, now) = (display.into(), was.into(), now.into());
        DisplayChanged { name: name.into(), display, was, now }
    };
    let display = |name: &str, title: &str| -> DisplaysConnectedRow {
        serde_json::from_value(json!({
            "name": name, "title": title, "on": true, "focused": false, "x": 0, "y": 0, "width": 1920,
            "height": 1080, "mode": "1920x1080@60", "modes": "3840x2160@60 1920x1080@60", "scale": 2,
            "scales": "1 2", "rotation": "90",
        }))
        .unwrap()
    };
    let all = [display("eDP-1", "Built-in display"), display("DP-1", "Dell"), display("DP-2", "Dell")];
    let light =
        [("eDP-1", 41.0), ("DP-1", 80.0)].map(|(name, v)| DisplaysLightRow { name: name.into(), brightness: v });
    let (backs, gone) = displays_back(
        &[
            changed("displays.set_brightness", "Built-in display", "62%", "40%"),
            changed("displays.set_brightness", "Dell (DP-1)", "62%", "40%"),
            // Only the larger resolution offers it.
            changed("displays.set_scale", "Dell (DP-2)", "1.5×", "2×"),
            changed("displays.set_mode", "Dell (DP-2)", "3840 × 2160 at 60 Hz", "1920 × 1080 at 60 Hz"),
            changed("displays.set_rotation", "Dell (DP-1)", "90°", "90°"),
            changed("displays.set_rotation", "Built-in display", "0°", "180°"),
            changed("displays.set_scale", "Eizo", "1×", "2×"),
            changed("services.start", "Dell (DP-1)", "a", "b"),
        ],
        &all,
        &light,
    );
    let said: Vec<_> = backs.iter().map(|(what, call)| format!("{what} | {}", call.request()["value"])).collect();
    assert_eq!(
        said,
        [
            r#"set the resolution of Dell (DP-2) back from 1920 × 1080 at 60 Hz to 3840 × 2160 at 60 Hz | {"display":"DP-2","mode":"3840x2160@60"}"#,
            r#"set the scale of Dell (DP-2) back from 2× to 1.5× | {"display":"DP-2","scale":"1.5"}"#,
            r#"set the brightness of Built-in display back from 41% to 62% | {"brightness":62.0,"display":"eDP-1"}"#,
        ]
    );
    assert_eq!(gone, ["Eizo is not connected, so its scale can't be set back to 1×."]);
}

/// A new arrangement is told in words, and taken back while the same displays are there.
#[test]
fn an_arrangement_can_be_taken_back() {
    let display = |name: &str, title: &str, x: i32, width: i32| {
        json!({
            "name": name, "title": title, "on": true, "focused": false, "x": x, "y": 0, "width": width,
            "height": 1000, "mode": "", "modes": "", "scale": 1, "scales": "1", "rotation": "0",
        })
    };
    let both = [display("DP-1", "Dell", 0, 2000), display("eDP-1", "Built-in display", 2000, 1000)];
    let change = |id: i32, now: &str| json!({"id": id.to_string(), "name": "displays.arrange", "now": now, "at": id});
    let log = [
        change(6, "Displays: DP-1=0x0 eDP-1=0x-1000 → DP-1=0x0 eDP-1=2000x0"),
        change(5, "Displays: taken back"),
        change(4, "Displays: DP-1=0x0 eDP-1=0x-1000 → DP-1=0x0 eDP-1=9x-1000"),
        change(3, "Displays: DP-1=1000x0 eDP-1=0x0 → DP-1=0x0 eDP-1=0x-1000"),
        // As it was logged once.
        change(2, "Taken back"),
        change(1, ""),
    ];
    let said = |displays: &[serde_json::Value]| {
        let mut s = AppState::default();
        for (metric, rows) in [(Metric::DisplaysConnected, displays), (Metric::AtmosChanges, &log)] {
            s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        }
        let back = |b: &Button| match &b.does {
            Does::Run(call) => call.request()["value"]["layout"].as_str().unwrap().to_string(),
            _ => panic!("{}", b.label),
        };
        changes(&s)
            .iter()
            .map(|e| (e.detail.clone(), e.buttons.first().map(back).unwrap_or_default()))
            .collect::<Vec<_>>()
    };
    let want = [
        ("Built-in display above Dell → Dell left of Built-in display", "DP-1=0x0 eDP-1=0x-1000"),
        ("Taken back", ""),
        ("Built-in display above Dell, moved along · changed since", ""),
        ("Built-in display left of Dell → Built-in display above Dell · changed since", ""),
        ("Taken back", ""),
        ("", ""),
    ];
    assert_eq!(said(&both), want.map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(said(&both[..1]).iter().all(|(_, back)| back.is_empty()), "one is gone");

    let rows = |all: &[serde_json::Value]| -> Vec<DisplaysConnectedRow> {
        all.iter().map(|row| serde_json::from_value(row.clone()).unwrap()).collect()
    };
    let to = |now: &str| DisplayChanged {
        name: "displays.arrange".into(),
        display: "Displays".into(),
        was: "DP-1=1000x0 eDP-1=0x0".into(),
        now: now.into(),
    };
    let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x0")], &rows(&both), &[]);
    assert_eq!(backs[0].0, "arrange the displays as before: Built-in display left of Dell");
    assert_eq!(backs[0].1.request()["value"], json!({"layout": "DP-1=1000x0 eDP-1=0x0"}));
    assert!(gone.is_empty());
    // Somebody has moved them since, or one is gone.
    let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x5")], &rows(&both), &[]);
    assert!(backs.is_empty() && gone.is_empty());
    let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x0")], &rows(&both[..1]), &[]);
    assert!(backs.is_empty() && gone.len() == 1);
}

/// What is on or off is told by what was done, and goes back by the opposite, while it still is so.
#[test]
fn what_was_switched_can_be_switched_back() {
    let mut s = AppState::default();
    let app = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "command": "", "comment": "", "source": "", "icon": "", "on": on, "at_login": on});
    let row = |id: i32, name: &str, now: &str| json!({"id": id.to_string(), "name": name, "now": now, "at": id});
    let agent = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "connected": on, "icon": "", "can_connect": true});
    let widget = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "about": "", "replaces": "", "on": on, "section": "", "at": 0, "own": false});
    let hook = |path: &str, on: bool| json!({"path": path, "name": "20-show.sh", "event": "font-set", "on": on});
    for (metric, rows) in [
        (Metric::AgentsInstalled, vec![agent("grok", "Grok", false), agent("pi", "Pi", false)]),
        (Metric::AppsStartup, vec![app("tray", "Tray", true), app("a", "Twice", true), app("b", "Twice", true)]),
        (Metric::AppsInstalled, vec![app("firefox", "Firefox", false), app("tray", "Tray", true)]),
        (Metric::HooksScripts, vec![hook("font-set.d/20-show.sh.sample", false)]),
        (Metric::BarWidgets, vec![widget("omarchy.clock", "Clock", false)]),
        (Metric::DiagnosticsCrashes, vec![json!({"name": "paint", "path": "", "times": 0, "notify": false})]),
        (
            Metric::AtmosChanges,
            vec![
                row(12, "diagnostics.notify_crashes", "paint: Off"),
                row(11, "bar.set_widget", "Clock: Off"),
                row(10, "bar.set_widget", "Gone: On"),
                row(9, "agents.connect", "Grok: Off"),
                row(8, "agents.connect", "Grok: On"),
                // Somebody has disconnected it since.
                row(7, "agents.connect", "Pi: On"),
                row(6, "apps.set_startup", "Tray: On"),
                row(5, "apps.set_startup", "Firefox: Off"),
                row(4, "apps.set_startup", "Twice: On"),
                row(3, "hooks.set", "font-set.d/20-show.sh: Off"),
                row(2, "hooks.set", "font-set.d/20-show.sh.sample: On"),
                row(1, "environment.set", "MODE: On"),
            ],
        ),
    ] {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    }
    let back = |b: &Button| match &b.does {
        Does::Run(call) => call.request()["value"].to_string(),
        _ => panic!("{}", b.label),
    };
    let said: Vec<_> = changes(&s)
        .into_iter()
        .map(|e| format!("{} | {} | {}", e.title, e.detail, e.buttons.first().map(back).unwrap_or_default()))
        .collect();
    let want = [
        r#"Diagnostics: Crash notifications turned off | paint | {"name":"paint","on":true}"#,
        r#"Bar: Removed from the bar | Clock | {"id":"omarchy.clock","on":true}"#,
        "Bar: Added to the bar | Gone | ",
        r#"Agentic: Disconnected | Grok | {"id":"grok","on":true}"#,
        "Agentic: Connected | Grok · undone | ",
        "Agentic: Connected | Pi | ",
        r#"Applications: Starts at login | Tray | {"id":"tray","on":false}"#,
        r#"Applications: No longer starts at login | Firefox | {"id":"firefox","on":true}"#,
        "Applications: Starts at login | Twice | ",
        r#"Hooks: Turned off | Show | {"on":true,"path":"font-set.d/20-show.sh.sample"}"#,
        "Hooks: Turned on | Show · undone | ",
        "Environment: Variable set | MODE: On | ",
    ];
    assert_eq!(said, want);
}

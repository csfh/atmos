//! The log of the changes.

use crate::{app, machine, on_trial, plain, press, reading, rect_of, settle, single, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// Readings that repeat the last don't draw the page, but what says how long ago something was
/// has to keep up.
#[test]
fn how_long_ago_a_change_was_keeps_up() {
    let drawn = |hub: Hub| {
        let mut s = machine(hub);
        let change = json!({"id": "1", "at": 1000.0, "name": "windows.blur", "now": "true"});
        s.metrics.put(Metric::AtmosChanges, Reading { rows: vec![change], ..reading(State::Ok, []) });
        let mut rt = app(s, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        // The dot at the top doesn't beat then.
        rt.state.away = true;
        settle(&mut rt);
        let before = rt.stats.commits;
        (0..90).for_each(|_| _ = rt.frame(1.0));
        rt.stats.commits - before
    };
    assert!((2..=4).contains(&drawn(Hub::Changes)), "{}", drawn(Hub::Changes));
    assert_eq!(drawn(Hub::Software), 0, "nothing there grows old");
}

/// A change leads to its setting, and what was done to the page it was done on.
#[test]
fn a_change_leads_to_its_setting() {
    let open = || {
        let mut s = machine(Hub::Changes);
        let row = |id: &str, name: &str, was: Option<&str>, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1.0});
        let rows = [
            row("1", "idle.lock", Some("300"), "600"),
            row("2", "services.stop", None, "sshd.service"),
            row("3", "gone.setting", Some("1"), "2"),
        ];
        let rows = rows.into_iter().map(|row| serde_json::from_value(row).unwrap()).collect();
        s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
        app(s, (1040.0, 900.0))
    };
    let mut rt = open();
    press(&mut rt, "list atmos.changes 1 show");
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Idle, Some("idle.lock")));
    let mut rt = open();
    press(&mut rt, "list atmos.changes 2 show");
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Services, None));
    // Of a later Atmos.
    assert!(open().find("list atmos.changes 3 show").is_none());
}

/// How long ago a change was made is quick to read. When it was is told to whoever points at it.
#[test]
fn a_change_tells_its_exact_time() {
    let mut s = machine(Hub::Changes);
    let row = json!({"id": "1", "at": 1e12, "when": "Sun 9 Sep 2001, 03:46", "name": "windows.blur", "was": "true", "now": "false"});
    let table = json!({"state": "ok", "at": 1, "rows": [row]});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let exact = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Sun 9 Sep 2001, 03:46");
    assert!(!exact(&rt));
    let [x, y, w, h] = rect_of(&rt, "/list atmos.changes 1 value");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(exact(&rt), "{:?}", rt.state.tip);

    // It is found by its date and its time.
    let mut s = machine(Hub::Changes);
    let row = |i: u32| json!({"id": format!("{i}"), "at": 1e12, "when": format!("Sun {i} Sep 2001, 03:4{}", i % 10), "name": "windows.blur", "was": "true", "now": "false"});
    let rows: Vec<_> = (1..13).map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, "list atmos.changes");
    for (query, count) in [("sun 12 sep", "1 of 12"), ("03:41", "2 of 12")] {
        rt.state.empty_field("list atmos.changes");
        rt.invalidate();
        write(&mut rt, query);
        assert!(texts(&rt).iter().any(|t| t == count), "{query}: {:?}", texts(&rt));
    }
}

/// Whoever is asked to keep a new arrangement is told which it is, and not where each display is in points.
#[test]
fn a_new_arrangement_is_told_in_words() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Displays);
        on_trial(&mut s);
        let mut trial = s.metrics.get(Metric::AtmosTrials).clone();
        trial.rows[0]["name"] = json!("displays.arrange");
        trial.rows[0]["change"] = json!("Displays: DP-2=1440x0 eDP-1=0x0 → DP-2=0x0 eDP-1=9000x0");
        s.metrics.put(Metric::AtmosTrials, trial);
        let rt = app(s, (width, 1200.0));
        let all = texts(&rt);
        assert!(all.iter().any(|t| t == "Keep the new arrangement?"), "{all:?}");
        let change = all.iter().find(|t| t.contains(" → ")).expect("it says what changes");
        assert!(change.contains(" left of ") && !change.contains("1440x0"), "{change}");
    }
}

/// When a change was made is told in one column, whether or not it can be undone or shown.
#[test]
fn the_times_of_changes_line_up() {
    // Far enough apart that none is part of another.
    let row = |id: u32, name: &str, was: &str, now: &str| json!({"id": id.to_string(), "at": f64::from(id) * 600_000.0, "when": "1 Jan 1970, 00:00", "name": name, "was": was, "now": now});
    let rows = vec![
        row(4, "windows.shadow", "true", "false"),
        row(3, "network.wifi", "false", "true"),
        row(2, "network.wifi", "true", "false"),
        row(1, "gone.since", "1", "2"),
    ];
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Changes);
        s.metrics.put(Metric::AtmosChanges, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let rt = app(s, (width, 900.0));
        let all = texts(&rt);
        let count = |what: &str| all.iter().filter(|t| *t == what).count();
        assert_eq!((count("Undo"), count("Show")), (2 + 1, 3), "the title of a section is the third");
        let ends: Vec<_> = rt
            .elements()
            .iter()
            .filter(|e| e.path.contains("atmos.changes") && e.path.ends_with("/value-box"))
            .map(|e| e.rect[0] + e.rect[2])
            .collect();
        assert_eq!(ends.len(), 4);
        assert!(ends.iter().all(|x| (x - ends[0]).abs() < 1.0), "{ends:?} at {width}");
    }
}

/// What it was and what it is now are both told, however long they are. The whole is in the tooltip.
#[test]
fn a_long_change_tells_both_ends() {
    let long =
        |name: &str| format!("/home/user/{name}-wallpaper-with-a-very-long-name-from-a-camera-20260412-183412.jpg");
    let row = |was: &str, now: &str| json!({"id": "1", "at": 1000.0, "when": "1 Jan 1970, 00:00", "name": "appearance.wallpaper", "was": was, "now": now});
    for (was, now, starts) in [
        (long("first"), long("second"), ("First Wall", "Second Wa")),
        ("/a/first.jpg".into(), long("second"), ("First →", "Second Wallpaper")),
        (long("first"), "/a/second.jpg".into(), ("First Wallpaper", "Second")),
    ] {
        for width in [560.0, 1040.0] {
            let mut s = machine(Hub::Changes);
            s.metrics.put(Metric::AtmosChanges, Reading { rows: vec![row(&was, &now)], ..reading(State::Ok, []) });
            // Without its menu there is nothing to say of whether the old one is still there.
            s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(now.clone())));
            let mut rt = app(s, (width, 900.0));
            let line = rt.elements().into_iter().find(|e| e.path.ends_with("atmos.changes 1 hint")).expect("no line");
            let words = line.text.clone().unwrap();
            let (_, after) = words.split_once(" → ").expect("no arrow");
            assert!(words.starts_with(starts.0) && after.starts_with(starts.1), "{width}: {words}");
            let needs = rune::text::advance(&words, atmos::theme::type_::HINT);
            assert!(needs <= line.rect[2] + 0.5, "{width}: “{words}” needs {needs} of {}", line.rect[2]);
            if words.contains('…') {
                rt.pointer_move(line.rect[0] + 5.0, line.rect[1] + 5.0);
                settle(&mut rt);
                let whole = |t: &str| !t.contains('…') && t.contains(" → ");
                assert!(rt.elements().iter().any(|e| e.path.contains("/tip/") && e.text.as_deref().is_some_and(whole)));
            } else {
                assert!(width > 1000.0, "{words}");
            }
        }
    }
}

/// The apps of the dock are one setting for profiles. The log has their names, and not what their files are called.
#[test]
fn the_apps_of_the_dock_are_logged_by_name() {
    let mut s = machine(Hub::Changes);
    let app = json!({"id": "google-chrome", "name": "Google Chrome", "comment": "", "source": "", "icon": "", "at_login": false});
    s.metrics
        .put(Metric::AppsInstalled, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [app]})).unwrap());
    s.metrics.put(Metric::DockApps, single(State::Ok, Value::Text(String::new())));
    let row = json!({"id": "1", "name": "dock.apps", "at": 1_700_000_000, "was": "google-chrome, gone", "now": ""});
    s.metrics
        .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
    let rt = crate::app(s, (1040.0, 800.0));
    let texts: Vec<_> = texts(&rt).iter().map(|text| plain(text)).collect();
    for said in ["Bar: Apps in the dock", "Google Chrome, gone → No apps"] {
        assert!(texts.iter().any(|text| text == said), "{said}: {texts:?}");
    }
}

/// The log has a heading for each stretch of time that has changes, by the ages in its rows. A search has none, and
/// neither has a log of a single day.
#[test]
fn the_log_has_headings_by_age() {
    const HOUR: f64 = 3_600_000.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() * 1000.0;
    let shown = |hours: &[f64], query: &str| {
        let mut s = machine(Hub::Changes);
        let row = |(i, hours): (usize, &f64)| json!({"id": i.to_string(), "at": now - hours * HOUR, "name": "audio.test", "now": format!("Number {i}")});
        let rows = hours.iter().enumerate().map(row).collect();
        s.metrics.put(Metric::AtmosChanges, Reading { rows, ..reading(State::Ok, []) });
        *s.field("list atmos.changes") = rune::TextEdit::new(query);
        let rt = app(s, (1040.0, 2000.0));
        let of_list = |e: &rune::ElementInfo| e.path.contains("list atmos.changes") && e.text.is_some();
        let all = rt.elements().into_iter().filter(of_list).filter_map(|e| e.text);
        all.filter(|t| t.ends_with(" ago") || ["Last ", "Older "].iter().any(|b| t.starts_with(b))).collect::<Vec<_>>()
    };
    let ages = [1.5, 23.5, 24.5, 160.0, 170.0, 700.0, 740.0, 741.0, 742.0, 743.0, 744.0, 745.0];
    let all = shown(&ages, "");
    let heads = |all: &[String]| all.iter().filter(|text| !text.ends_with(" ago")).cloned().collect::<Vec<_>>();
    assert_eq!(heads(&all), ["Last 24 hours", "Last 7 days", "Last 30 days", "Older changes"]);
    assert!(all[1..4] == ["1 h ago", "23 h ago", "Last 7 days"], "{all:?}");
    assert!(heads(&shown(&ages, "number")).is_empty());
    assert!(heads(&shown(&ages[..2], "")).is_empty());
}

/// The log has the names that menus give to what was chosen, and knows what was changed outside Atmos, also when
/// their pages were never open. For that the page reads those settings, and no others.
#[test]
fn the_log_reads_what_it_is_about() {
    let mut s = machine(Hub::Changes);
    let row = |id: &str, name: &str, was: &str, now: &str| json!({"id": id, "at": 1000, "name": name, "was": was, "now": now});
    let rows = [
        row("1", "defaults.editor", "nvim", "cursor"),
        row("2", "bar.position", "top", "left"),
        row("3", "windows.shadow", "true", "false"),
    ];
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    s.metrics.put(Metric::DefaultsEditor, reading(State::Pending, []));
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let follows = |rt: &Runtime<AppState>, metric| rt.state.followed_metrics().contains(&metric);
    for metric in [Metric::DefaultsEditor, Metric::BarPosition, Metric::WindowsShadow] {
        assert!(follows(&rt, metric), "{metric:?}");
    }
    assert!(!follows(&rt, Metric::DefaultsBrowser), "the log says nothing of it");
    let editors = json!([{"value": "nvim", "label": "Neovim"}, {"value": "cursor", "label": "Cursor"}]);
    let said = json!({"state": "ok", "at": 1, "values": {"": "cursor"}, "options": editors});
    rt.state.metrics.put(Metric::DefaultsEditor, serde_json::from_value(said).unwrap());
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|text| plain(text) == "Neovim → Cursor"), "{:?}", texts(&rt));
    rt.state.open(Hub::Home);
    assert!(!follows(&rt, Metric::DefaultsEditor), "only where the log is");
}

/// How long ago something was goes on while its page is open, though nothing else is read.
#[test]
fn times_ago_go_on() {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    // An hour ago in three seconds.
    let at = (now() - 3597.0) * 1000.0;
    let change = json!({"id": "1", "at": at, "name": "windows.blur", "was": "true", "now": "false"});
    let crash = json!({"name": "paint", "path": "", "times": 1.0, "notify": true, "last": at});
    let pages = [
        (Hub::Changes, Metric::AtmosChanges, change, ""),
        (Hub::Diagnostics, Metric::DiagnosticsCrashes, crash, "Last crash "),
    ];
    let windows: Vec<_> = pages
        .into_iter()
        .map(|(hub, metric, row, before)| {
            let mut s = machine(hub);
            s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
            let mut rt = app(s, (1040.0, 3000.0));
            rt.poll = Some(atmos::live::poll);
            settle(&mut rt);
            (rt, metric, before)
        })
        .collect();
    std::thread::sleep(std::time::Duration::from_secs_f64((at / 1000.0 + 3601.0 - now()).max(0.0)));
    for (mut rt, metric, before) in windows {
        for _ in 0..70 {
            rt.frame(1.0);
        }
        let want = format!("{before}1 h ago");
        assert!(texts(&rt).iter().any(|text| plain(text) == want), "{metric:?}: {:?}", texts(&rt));
    }
}

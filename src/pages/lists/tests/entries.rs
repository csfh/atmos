//! What goes for the rows of every list, and the names in them.

use super::super::super::tests::check;
use super::super::super::{Item, of};
use super::super::*;
use super::machine;
use crate::hub::Hub;
use crate::metrics::{Metric, Reading, State, Value};
use crate::pages::{Button, Entry};
use crate::state::AppState;
use serde_json::json;
use std::rc::Rc;

#[test]
fn what_is_chosen_by_its_looks_has_a_name_too() {
    for (metric, name) in [
        (Metric::AppearanceTheme, "Appearance: Theme"),
        (Metric::AppearanceWallpaper, "Appearance: Wallpaper"),
        (Metric::AppearanceAccent, "Appearance: Accent color"),
    ] {
        assert_eq!(setting(metric.name()), name);
    }
}

/// The update channel in use says so, and the others can be switched to, after a question.
#[test]
fn an_update_channel_is_switched_to() {
    let shown = |now: &str, all: &[&str]| -> Vec<(String, String, Option<String>)> {
        let mut s = AppState::default();
        let rows: Vec<_> = all.iter().map(|id| json!({"id": id, "on": *id == now})).collect();
        let rows = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SystemChannels, serde_json::from_value(rows).unwrap());
        let title = |e: &Entry| {
            let button = e.buttons.first()?;
            assert!(button.confirm.as_ref().is_some_and(|asked| asked.contains("password")));
            button.title.clone()
        };
        super::super::channels(&s).iter().map(|e| (e.title.clone(), e.value.clone(), title(e))).collect()
    };
    let row = |name: &str, value: &str, asks: Option<&str>| (name.into(), value.into(), asks.map(Into::into));
    let want = [
        row("Stable", "In use", None),
        row("Release candidate", "", Some("Switch to the release candidate channel?")),
        row("Edge", "", Some("Switch to the edge channel?")),
    ];
    assert_eq!(shown("stable", &["stable", "rc", "edge"]), want);
    // Without knowing which it is, each can be chosen.
    assert!(shown("unknown", &["stable", "rc", "edge"]).iter().all(|(_, _, asks)| asks.is_some()));
    assert_eq!(shown("dev", &["stable", "rc", "edge", "dev"])[3], row("Development", "In use", None));
}

/// Or a list would move as it is read.
#[test]
fn whether_a_list_has_marks_is_known_before_it_is_read() {
    let s = machine();
    for list in Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items) {
        let Item::List(list) = list else { continue };
        for entry in list.entries(&s).iter() {
            assert_eq!(entry.mark.is_some(), list.table().is_some_and(crate::pages::marked), "{}", entry.key);
        }
    }
}

#[test]
fn a_shortcut_is_found_by_its_keys() {
    let all = own_shortcuts(&AppState::default());
    let found: Vec<_> = all.iter().filter(|e| e.matches("ctrl j")).map(|e| e.title.as_str()).collect();
    assert_eq!(found, ["Next page"]);
    // As shortcuts are mostly typed.
    for typed in ["ctrl+j", "ctrl + j"] {
        assert!(all.iter().filter(|e| e.matches(typed)).map(|e| &e.title).eq(["Next page"]), "{typed}");
    }
}

#[test]
fn a_large_list_is_made_once_for_each_reading() {
    let mut s = machine();
    // atmosd has no log of a machine that is made up.
    let row = |id: &str, name: &str| json!({"id": id, "at": 1000, "name": name, "was": "true", "now": "false"});
    let log = json!({"state": "ok", "at": 1, "rows": [row("2", "windows.blur"), row("1", "windows.shadow")]});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(log).unwrap());
    let items = Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items);
    let lists = items.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
    let kept: Vec<_> = lists.filter(|list| list.kept).collect();
    assert!(kept.len() >= 7);
    // Several are kept at once, as a page may have more than one.
    let first: Vec<_> = kept.iter().map(|list| list.entries(&s)).collect();
    assert!(kept.iter().zip(&first).all(|(list, all)| Rc::ptr_eq(all, &list.entries(&s))));
    for list in kept {
        let table = list.table().unwrap();
        let all = list.entries(&s);
        assert!(!all.is_empty() && Rc::ptr_eq(&all, &list.entries(&s)), "{table:?}");
        // So is the text that they are searched by.
        assert!(all.iter().all(|e| e.matches(&e.title.to_lowercase())));
        assert!(list.entries(&s).iter().all(|e| e.sought.get().is_some()), "{table:?}");

        // All that its rows say is in its readings.
        let mut alone = AppState::default();
        // Those that the log is about are read with it.
        let logged: &[Metric] =
            if table == Metric::AtmosChanges { &[Metric::WindowsBlur, Metric::WindowsShadow] } else { &[] };
        for &metric in list.metrics.iter().chain(logged) {
            alone.metrics.put(metric, s.metrics.get(metric).clone());
        }
        let said = |all: &[Entry]| {
            let said = all.iter().map(|e| (e.name(), e.detail.clone(), e.value.clone(), e.work_keys().collect()));
            said.collect::<Vec<(_, _, _, Vec<_>)>>()
        };
        assert_eq!(said(&all), said(&list.entries(&alone)), "{table:?}");

        // Any of them can change what they say.
        for &metric in list.metrics {
            let before = list.entries(&s);
            s.metrics.put(metric, s.metrics.get(metric).clone());
            assert!(!Rc::ptr_eq(&before, &list.entries(&s)), "{table:?} by {metric:?}");
        }

        let mut next = s.metrics.get(table).clone();
        // The last of the shortcuts is told with another of the same keys.
        let last = if table == Metric::KeysShortcuts { 1 } else { next.rows.len() - 1 };
        next.rows.remove(last);
        s.metrics.put(table, next);
        assert_eq!(list.entries(&s).len(), all.len() - 1, "{table:?}");
    }
}

#[test]
fn every_row_can_do_what_it_offers() {
    let mut s = machine();
    let changes = json!([
        {"id": "2", "at": 1.0, "name": "audio.volume", "was": "30", "now": "40"},
        {"id": "1", "at": 1.0, "name": "bluetooth.pair", "now": "00"},
    ]);
    s.metrics.put(
        Metric::AtmosChanges,
        Reading { rows: changes.as_array().unwrap().clone(), state: State::Ok, ..Reading::default() },
    );
    for &hub in Hub::ALL {
        for item in of(hub).iter().flat_map(|section| section.items) {
            let Item::List(list) = item else { continue };
            let rows = (list.rows)(&s);
            let name = list.table().map_or("this window", Metric::name);
            let read =
                list.table().is_none_or(|t| !(s.metrics.get(t).rows.is_empty() && s.metrics.get(t).values.is_empty()));
            assert_eq!(!rows.is_empty(), read, "{name}");
            let mut keys = std::collections::BTreeSet::new();
            for row in rows {
                assert!(keys.insert(row.key.clone()), "{name} has {} twice", row.key);
                assert!(!row.title.is_empty(), "{name}: {} has no title", row.key);
                for button in &row.buttons {
                    check(button, name);
                }
                // One that is all there is to its row is called as that.
                let called = |own: &'static str| if own.is_empty() { row.title.clone() } else { own.to_string() };
                let calls = row.switch.iter().map(|(label, _, call)| (called(label), call.clone()));
                let picks = row.picks.iter();
                let picked = picks.flat_map(|p| p.options.iter().map(|o| (called(p.label), (p.choose)(&o.value))));
                for (label, call) in calls.chain(picked) {
                    assert!(call.subject().is_some(), "{name}: {label} doesn't show at once what was chosen");
                    check(&Button::run(&label, call), name);
                }
                if let Some((.., call)) = &row.switch {
                    assert_eq!(call.subject(), call.opposite().subject(), "{name}");
                }
                for pick in &row.picks {
                    let mut subjects: Vec<_> = pick.options.iter().map(|o| (pick.choose)(&o.value).subject()).collect();
                    subjects.dedup();
                    assert_eq!(subjects.len(), 1, "{name}: {}", pick.label);
                    // One that adds something has nothing chosen.
                    let chosen = row.key == "add" || pick.options.iter().any(|o| o.value == pick.now);
                    assert!(chosen, "{name}: {} isn't offered", pick.now);
                }
            }
        }
    }
}

#[test]
fn a_widget_says_what_it_shows() {
    let mut s = AppState::default();
    let row = |id: &str, about: &str, replaces: &str| json!({"id": id, "name": "", "about": about, "replaces": replaces, "on": true, "section": "left", "at": 0, "own": false});
    let rows = [
        row("omarchy.clock", "Date/time label", ""),
        row("omarchy.new", "Something new.", ""),
        row("me.clock", "Date/time label", "Clock"),
        row("me.shelf", "Holds files.", ""),
    ];
    s.metrics.put(Metric::BarWidgets, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let said: Vec<_> = widgets(&s).into_iter().map(|e| e.detail).collect();
    assert_eq!(said, ["Time and date, with a calendar", "Something new", "Replaces the widget Clock", "Holds files"]);

    // What is in the drawer of the tray can't be seen without that.
    let in_drawer = |tray: bool| {
        let row = |id: &str, on: bool, section: &str| json!({"id": id, "name": "", "about": "Mail", "replaces": "", "on": on, "section": section, "at": 0, "own": false});
        let rows = [row("omarchy.tray", tray, "right"), row("me.mail", true, "tray")];
        let mut s = AppState::default();
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::BarWidgets, table);
        widgets(&s).pop().unwrap().detail
    };
    assert_eq!(in_drawer(true), "In the system tray · Mail");
    assert_eq!(in_drawer(false), "Not visible while System tray is off");
}

/// Under its name nothing says that name once more.
#[test]
fn a_name_is_not_said_twice() {
    let mut s = AppState::default();
    let app = |name: &str, about: &str| json!({"id": name, "name": name, "comment": about, "source": "", "at_login": false, "icon": ""});
    let rows = [app("Firefox", "Browse the web"), app("Zed", "zed "), app("Kitty", ""), app("Zoom", "Zoom calls")];
    s.metrics
        .put(Metric::AppsInstalled, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let said: Vec<_> = apps::apps(&s).into_iter().map(|e| e.detail).collect();
    assert_eq!(said, ["Browse the web", "", "", "Zoom calls"]);
    // The value of a variable is no description, whatever it is.
    let row = json!({"name": "EDITOR", "value": "editor", "mine": true, "secret": false});
    let vars = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap();
    s.metrics.put(Metric::EnvironmentVariables, vars);
    assert_eq!(variables(&s)[0].detail, "editor");
}

/// The log names a time zone as its menu does, also before the page of that menu was open.
#[test]
fn a_time_zone_goes_by_its_city() {
    let s = AppState::default();
    for (zone, city) in
        [("America/New_York", "New York"), ("America/Kentucky/Louisville", "Louisville"), ("UTC", "UTC")]
    {
        assert_eq!(super::super::changes::named(&s, Metric::SystemTimezone, &Value::Text(zone.into())), city);
    }
}

/// Every symbol that Omarchy types has a name, where Omarchy is installed.
#[test]
fn symbols_have_names() {
    let file = std::fs::read_to_string("/usr/share/omarchy/default/xcompose").unwrap_or_default();
    let texts: Vec<_> = file.lines().filter_map(|line| line.split_once(": \"")?.1.split('"').next()).collect();
    assert!(file.is_empty() || texts.len() > 10, "{file}");
    for text in texts {
        assert!(!super::super::symbol_name(text).is_empty(), "{text} has no name");
    }
    assert_eq!(super::super::symbol_name("ann@example.org"), "");
}

/// What programs say about themselves reads as if one had written it.
#[test]
fn descriptions_are_written_alike() {
    for (name, about, want) in [
        ("git", "the fast distributed version control system", "The fast distributed version control system"),
        ("Cursor", "The AI Code Editor.", "The AI Code Editor"),
        ("exfatprogs", "exFAT filesystem utilities", "exFAT filesystem utilities"),
        ("containerd", "containerd container runtime", "containerd container runtime"),
        // Those that say nothing.
        ("Mail", "mail", ""),
        ("Mail", "Mail.", ""),
        ("com.example.player", "player", ""),
        ("Mail", " ", ""),
        // A period that belongs there.
        ("a", "Edits pictures, sounds, etc.", "Edits pictures, sounds, etc."),
        ("a", "Loading...", "Loading..."),
        ("a", "Keeps notes. Finds them again.", "Keeps notes. Finds them again."),
    ] {
        assert_eq!(super::super::described(name, about), want, "{about}");
    }
    let mut s = AppState::default();
    let mut put = |metric: Metric, row: serde_json::Value| {
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
    };
    let about = "reads the sensors of a machine.";
    let service = json!({"name": "x.service", "about": about, "state": "active", "running": true, "failed": false,
        "at_start": true, "can_enable": true});
    put(Metric::ServicesUser, service.clone());
    put(Metric::ServicesSystem, service);
    put(Metric::SoftwarePackages, json!({"name": "x", "version": "1", "about": about, "size": 1, "source": "a"}));
    put(Metric::SoftwareUpdates, json!({"name": "x", "version": "1", "available": "2", "about": about}));
    let app = json!({"id": "x", "name": "X", "icon": "", "comment": about, "command": "x", "on": true});
    put(Metric::AppsStartup, app);
    let all = [user_services(&s), system_services(&s), packages(&s), updates(&s), startup(&s)];
    for rows in all {
        assert!(rows[0].detail.starts_with("Reads the sensors of a machine"), "{}", rows[0].detail);
        assert!(!rows[0].detail.contains("machine."), "{}", rows[0].detail);
    }
}

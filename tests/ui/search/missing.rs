//! Searching for what is not there.

use crate::{announced, app, key, machine, press, reading, rect_of, settle, single, spoken, texts, write};
use atmos::metrics::{Absence, Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// What a search leaves is only seen, as the keyboard stays in the field. So it is announced.
#[test]
fn a_search_says_what_it_leaves() {
    // Each once: neither as an announcement in several parts, nor written there as well.
    let heard = |rt: &Runtime<AppState>, what: &str| {
        assert_eq!(announced(rt), [what]);
        let all = spoken(rt).into_iter().filter(|(node, _)| node["name"] == what || node["value"] == what).count();
        assert_eq!(all, 1, "{what}");
    };
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    s.metrics.put(Metric::SystemTimezone, zones);
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    assert!(announced(&rt).is_empty(), "{:?}", announced(&rt));
    for (query, what) in [("zone 3", "13 options"), ("7", "1 option"), ("x", "Nothing matches “zone 37x”")] {
        write(&mut rt, query);
        settle(&mut rt);
        heard(&rt, what);
    }

    let mut rt = app(machine(Hub::Home), (1040.0, 1200.0));
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    write(&mut rt, "qqq");
    settle(&mut rt);
    heard(&rt, "Nothing matches “qqq”");
}

/// A search for a setting that this machine doesn't have leads to the line that says so.
#[test]
fn a_search_leads_to_what_is_missing() {
    let list = |rt: &mut Runtime<AppState>| {
        let mouse = json!({"state": "ok", "at": 1, "rows": [{"id": "a", "name": "A", "kind": "Mouse"}]});
        rt.state.metrics.put(Metric::InputDevices, serde_json::from_value(mouse).unwrap());
        rt.invalidate();
        (0..5).for_each(|_| settle(rt));
    };
    let mut rt = app(machine(Hub::Home), (1040.0, 420.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "search");
    write(&mut rt, "tap to click");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    // The readings of a page come once it is open.
    list(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Input);
    let all = rt.elements();
    let line = all.iter().find(|e| e.path.ends_with("/input.tap_to_click")).unwrap();
    assert!(line.fill.a > 0.0, "it isn't marked");
    assert!(line.rect[1] > 60.0 && line.rect[1] + line.rect[3] < 420.0, "out of view at {:?}", line.rect);
    assert!(texts(&rt).contains(&"No touchpad".into()));
    // By itself it isn't marked.
    rt.state.open(Hub::Home);
    rt.state.open(Hub::Input);
    settle(&mut rt);
    list(&mut rt);
    assert!(texts(&rt).contains(&"No touchpad".into()));
    assert!(!rt.elements().iter().any(|e| e.path.ends_with("/input.tap_to_click")));
}

/// What this machine doesn't have comes after what fits as well, but before what only has to do with it.
#[test]
fn what_is_missing_is_found_last() {
    let mut s = machine(Hub::Home);
    let names = |s: &mut AppState, query: &str| -> Vec<String> {
        s.search.query = query.into();
        s.found().iter().filter(|f| f.key.is_some() && f.thing.is_none()).map(|f| f.name().to_string()).collect()
    };
    let before = names(&mut s, "time");
    let place = |all: &[String], name: &str| all.iter().position(|n| n == name).unwrap();
    assert!(place(&before, "Time remaining") < place(&before, "Set the time automatically"), "{before:?}");
    s.metrics
        .put(Metric::BatteryTimeLeft, Reading { reason: Some("no battery".into()), ..reading(State::Unavailable, []) });
    let after = names(&mut s, "time");
    let at = |name: &str| place(&after, name);
    assert!(
        at("Time zone") < at("Time remaining") && at("Set the time automatically") < at("Time remaining"),
        "{after:?}"
    );
    assert!(at("Time remaining") < at("Clock format"), "{after:?}");
    assert_eq!(after.len(), before.len());
    // Nothing else is called that.
    assert_eq!(names(&mut s, "time remaining")[0], "Time remaining");
}

/// A setting that this machine doesn't have says so where it is found, also before its page was opened. Once there is
/// one, it is found as any other.
#[test]
fn a_search_tells_what_is_missing() {
    let mut s = machine(Hub::Home);
    // Their pages weren't open yet.
    s.metrics.put(Metric::BatteryChargeLimit, Reading::default());
    s.metrics.put(Metric::AudioVolume, Reading::default());
    s.memory.missing.insert("battery.charge_limit".into(), Absence::of("battery"));
    s.memory
        .missing
        .insert("audio.volume".into(), Absence { reason: "pactl is not installed".into(), ..Absence::default() });
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let below = |rt: &mut Runtime<AppState>, query: &str, key: &str| {
        press(rt, "search");
        write(rt, query);
        let all = rt.elements();
        let of = |end: &str| all.iter().find(|e| e.path.contains(key) && e.path.ends_with(end)).unwrap().clone();
        let (page, label) = (of(" page"), of(" label"));
        rt.state.clear_search();
        rt.invalidate();
        settle(rt);
        (page.text.unwrap(), label.text_color)
    };
    let (none, faint) = below(&mut rt, "limit charging", "battery.charge_limit");
    assert_eq!(none, "No battery");
    let (there, plain) = below(&mut rt, "swappiness", "tweaks.swappiness");
    assert_eq!(there, "Tweaks");
    assert_ne!(faint, plain);
    assert!(below(&mut rt, "loud", "audio.volume").0.starts_with("Not available"));
    // A chart and a setting are both called so.
    let levels = |rt: &mut Runtime<AppState>| {
        rt.state.search.query = "battery level".into();
        rt.state.found().iter().filter(|found| found.name() == "Battery level").count()
    };
    assert_eq!(levels(&mut rt), 2);
    rt.state.metrics.put(Metric::BatteryCharge, reading(State::Unavailable, []));
    assert_eq!(levels(&mut rt), 1);
    // The page with the limit was never open, but another told of the battery.
    let none = Reading { reason: Some("no battery".into()), ..reading(State::Unavailable, []) };
    rt.state.metrics.put(Metric::BatteryCharge, none);
    rt.state.search.query.clear();
    rt.state.memory.missing.remove("battery.charge_limit");
    assert_eq!(below(&mut rt, "limit charging", "battery.charge_limit").0, "No battery");
    // Without a touchpad there is no swiping on it, on whichever page that was told.
    rt.state.search.query.clear();
    rt.state.metrics.put(Metric::InputDevices, Reading::default());
    rt.state.memory.missing.insert("input.tap_to_click".into(), Absence::of("touchpad"));
    assert_eq!(below(&mut rt, "swipe", "workspaces.swipe").0, "No touchpad");
    // The search reads the devices, and not that setting.
    let mouse = json!({"state": "ok", "at": 1, "rows": [{"id": "a", "name": "A", "kind": "Mouse"}]});
    rt.state.metrics.put(Metric::InputDevices, serde_json::from_value(mouse).unwrap());
    rt.state.metrics.put(Metric::WorkspacesSwipe, Reading::default());
    rt.state.memory.missing.clear();
    assert_eq!(below(&mut rt, "swipe", "workspaces.swipe").0, "No touchpad");
    // It is there after all.
    rt.state.metrics.put(Metric::BatteryChargeLimit, single(State::Ok, Value::Flag(true)));
    rt.invalidate();
    assert_eq!(below(&mut rt, "limit charging", "battery.charge_limit"), ("Power / Battery".into(), plain));
}

/// A search without results keeps what was typed and offers another. One for a shortcut tells its keys, and
/// leads to it in their list.
#[test]
fn a_search_is_no_dead_end() {
    let s = machine(Hub::Home);
    let row = |i: usize| json!({"id": format!("{i}"), "keys": "Super + V", "does": if i == 30 { "Lantern picker".into() } else { format!("Thing {i}") }, "also": []});
    let rows: Vec<_> = (0..40).map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    let mut rt = app(s, (1040.0, 500.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "search");
    write(&mut rt, "aword".repeat(9).as_str());
    settle(&mut rt);
    let (side, how) = (rect_of(&rt, "/sidebar"), rect_of(&rt, "/no-match/empty/words/how"));
    assert!(how[0] >= side[0] && how[0] + how[2] <= side[0] + side[2], "{how:?} in {side:?}");
    press(&mut rt, "search-again");
    write(&mut rt, "printer");
    settle(&mut rt);
    assert!(texts(&rt).contains(&"No results".into()));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.search.query, "printer");
    press(&mut rt, "search-again");
    assert!(rt.state.search.query.is_empty() && rt.state.search.field.focused);

    rt.state.metrics.put(Metric::KeysShortcuts, serde_json::from_value(table).unwrap());
    write(&mut rt, "lanter");
    settle(&mut rt);
    let all = texts(&rt);
    let from = all.iter().position(|t| t == "Keyboard shortcuts").expect("no shortcuts");
    assert_eq!(all[from + 1..][..2], ["Lantern picker", "Super + V"]);
    assert!(rt.accessibility_json().to_string().contains("Lantern picker, Super + V"));
    // Many are alike. They don't fill the results.
    press(&mut rt, "clear");
    write(&mut rt, "thing");
    assert_eq!(rt.state.found().iter().filter(|f| f.is_shortcut() && !f.is_all()).count(), 4);
    press(&mut rt, "clear");
    // With a typo in it, too.
    write(&mut rt, "lantrn");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Keybindings);
    assert_eq!(rt.state.typed("list keys.shortcuts"), "Lantern picker");
    assert!(texts(&rt).contains(&"Lantern picker".into()) && !texts(&rt).contains(&"Thing 3".into()));
    let row = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Lantern picker")).unwrap().rect;
    assert!(row[1] > 40.0 && row[1] + row[3] < 480.0, "{row:?}");
}

/// What nothing here is called may be a package. There are too many of them to look through each time, so
/// it is offered, and goes on in their list even if that has to be read first.
#[test]
fn a_search_without_results_goes_on_in_the_packages() {
    let list = "list software.packages";
    let row = |name: &str| json!({"name": name, "version": "1", "about": "", "size": 1, "source": "Package"});
    let names = (0..20).map(|i| format!("package-{i}")).chain(["xqzutil".into()]);
    let packages = Reading { rows: names.map(|name| row(&name)).collect(), ..reading(State::Ok, []) };
    for read in [true, false] {
        let mut s = machine(Hub::Sound);
        let table = if read { packages.clone() } else { Reading::default() };
        s.metrics.put(Metric::SoftwarePackages, table);
        let mut rt = app(s, (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, "search");
        write(&mut rt, "xqzutil");
        assert!(texts(&rt).contains(&"No results".into()));
        press(&mut rt, "search-packages");
        assert_eq!(rt.state.active_hub, Hub::Software);
        assert!(!rt.state.searching() && !rt.state.search.field.focused);
        rt.state.metrics.put(Metric::SoftwarePackages, packages.clone());
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rt.state.typed(list), "xqzutil");
        assert!(texts(&rt).contains(&"1 of 21".into()), "{read}");
        let field = rect_of(&rt, "/list software.packages");
        assert!(field[1] > 48.0 && field[1] + field[3] < 700.0, "{read}: it is out of sight: {field:?}");
        // It is typed on there.
        write(&mut rt, "s");
        assert_eq!(rt.state.typed(list), "xqzutils", "{read}");
    }
}

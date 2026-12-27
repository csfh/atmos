//! Searching for what is not there.

use super::found;
use crate::{
    Atmosd, Reading, State, an_option, announced, app, key, machine, press, reading, rect_of, settle, spoken, texts,
    value, without, write,
};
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
    let mut zones = s.feed.reading("system.timezone").clone();
    zones.options = (0..40).map(|i| an_option(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    s.feed.put("system.timezone", zones);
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
    // It stands for all that a touchpad has.
    const LINE: &str = "/missing input.touchpad_natural_scroll";
    let list = |rt: &mut Runtime<AppState>| {
        let mouse = json!({"state": "ok", "at": 1, "rows": [{"id": "a", "name": "A", "kind": "Mouse"}]});
        rt.state.feed.put("input.devices", serde_json::from_value(mouse).unwrap());
        rt.invalidate();
        (0..5).for_each(|_| settle(rt));
    };
    let mut rt = app(machine(Hub::Home), (1040.0, 420.0));
    press(&mut rt, "search");
    write(&mut rt, "tap to click");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    // The readings of a page come once it is open.
    list(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Input);
    let all = rt.elements();
    let line = all.iter().find(|e| e.path.ends_with(LINE)).unwrap();
    assert!(line.fill.a > 0.0, "it isn't marked");
    assert!(line.rect[1] > 60.0 && line.rect[1] + line.rect[3] < 420.0, "out of view at {:?}", line.rect);
    assert!(texts(&rt).contains(&"No touchpad".into()));
    // By itself it isn't marked.
    rt.state.open(Hub::Home);
    rt.state.open(Hub::Input);
    rt.invalidate();
    settle(&mut rt);
    list(&mut rt);
    assert!(texts(&rt).contains(&"No touchpad".into()));
    assert!(!rt.elements().iter().any(|e| e.path.ends_with(LINE) && e.fill.a > 0.0));
}

/// What this machine doesn't have comes after what fits as well, but before what only has to do with it.
#[test]
fn what_is_missing_is_found_last() {
    let mut s = machine(Hub::Home);
    let names = |s: &mut AppState, query: &str| -> Vec<String> {
        let all = found(s, query).into_iter();
        all.filter(|f| f.kind == "setting").map(|f| f.label).collect()
    };
    let before = names(&mut s, "time");
    let place = |all: &[String], name: &str| all.iter().position(|n| n == name).unwrap();
    assert!(place(&before, "Time remaining") < place(&before, "Set the time automatically"), "{before:?}");
    s.feed.put("battery.time_left", Reading { reason: Some("no battery".into()), ..reading(State::Unavailable, []) });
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
    s.feed.put("battery.charge_limit", without("battery"));
    let reason = Some("pactl is not installed".into());
    s.feed.put("audio.volume", Reading { reason, ..reading(State::Unavailable, []) });
    let mut rt = app(s, (1040.0, 900.0));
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
        found(&mut rt.state, "battery level").iter().filter(|found| found.label == "Battery level").count()
    };
    assert_eq!(levels(&mut rt), 2);
    rt.state.feed.put("battery.charge", without("battery"));
    assert_eq!(levels(&mut rt), 1);
    // Without a touchpad there is no swiping on it.
    rt.state.search.query.clear();
    // The search reads the devices, and not that setting.
    let mouse = json!({"state": "ok", "at": 1, "rows": [{"id": "a", "name": "A", "kind": "Mouse"}]});
    rt.state.feed.put("input.devices", serde_json::from_value(mouse).unwrap());
    rt.state.feed.put("workspaces.swipe", Reading::default());
    assert_eq!(below(&mut rt, "swipe", "workspaces.swipe").0, "No touchpad");
    // It is there after all.
    rt.state.feed.put("battery.charge_limit", value(true));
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

    rt.state.feed.put("keys.shortcuts", serde_json::from_value(table).unwrap());
    write(&mut rt, "lanter");
    settle(&mut rt);
    let all = texts(&rt);
    let from = all.iter().position(|t| t == "Keyboard shortcuts").expect("no shortcuts");
    assert_eq!(all[from + 1..][..2], ["Lantern picker", "Super + V"]);
    assert!(rt.accessibility_json().to_string().contains("Lantern picker, Super + V"));
    // Many are alike. They don't fill the results.
    press(&mut rt, "clear");
    write(&mut rt, "thing");
    assert_eq!(rt.state.found().iter().filter(|f| f.kind == "shortcut" && !f.all).count(), 4);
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
        s.feed.put("software.packages", table);
        let mut rt = app(s, (1040.0, 700.0));
        press(&mut rt, "search");
        write(&mut rt, "xqzutil");
        assert!(texts(&rt).contains(&"No results".into()));
        press(&mut rt, "search-packages");
        assert_eq!(rt.state.active_hub, Hub::Software);
        assert!(!rt.state.searching() && !rt.state.search.field.focused);
        rt.state.feed.put("software.packages", packages.clone());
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

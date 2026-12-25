//! The search in the sidebar, and what it leads to.

use atmos::pages::Found;
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::{announced, app, key, machine, press, reading, rect_of, settle, single, spoken, texts, unread, write};
use atmos::metrics::{Action, Call, Metric, Reading, State, Value};
use atmos::state::{Landing, Ringed};
use atmos::{AppState, Hub};

#[test]
fn search_opens_pages_and_settings() {
    for width in [1040.0, 600.0] {
        let mut rt = app(AppState::default(), (width, 720.0));
        press(&mut rt, if width < 760.0 { "search-open" } else { "search" });
        assert!(rt.state.search.focused, "at {width}");
        write(&mut rt, "blueto");
        assert!(rt.find("nav-bluetooth").is_some());
        assert!(rt.find("nav-home").is_none());
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, Hub::Bluetooth);
        assert!(rt.state.search_query.is_empty());
    }

    let mut rt = app(AppState::default(), (1040.0, 720.0));
    press(&mut rt, "search");
    write(&mut rt, "caps lock");
    press(&mut rt, "found-input-input.caps_lock");
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Input, Some("input.caps_lock")));
    assert_eq!(rt.state.scroll_to.as_deref(), Some("input.caps_lock"));
    assert!(rt.find("input.caps_lock").is_some());
}

/// One highlight moves through what search found, by the arrows or the pointer, and Enter opens it.
/// Nothing opens on the way.
#[test]
fn search_results_are_chosen_from_the_keyboard() {
    let search = |query: &str| {
        let mut rt = app(AppState::default(), (1040.0, 480.0));
        press(&mut rt, "search");
        write(&mut rt, query);
        rt
    };
    let row = |rt: &Runtime<AppState>, i: usize| rt.state.found()[i].row();
    let highlighted = |rt: &Runtime<AppState>| rt.state.highlighted(&rt.state.found());

    let mut rt = search("s");
    let last = rt.state.found().len() - 1;
    assert!(last > 12, "too few results to scroll");
    key(&mut rt, Key::Up);
    assert_eq!(highlighted(&rt), 0);
    (0..3).for_each(|_| key(&mut rt, Key::Down));
    assert_eq!((highlighted(&rt), rt.state.active_hub), (3, Hub::Home));
    (0..9).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert_eq!(highlighted(&rt), last);
    let (all, end) = (rt.elements(), format!("/{}", row(&rt, last)));
    let [_, y, _, h] = all.iter().find(|e| e.path.ends_with(&end)).unwrap().rect;
    assert!(y >= 0.0 && y + h <= 480.0, "the highlight is out of view at {y}");
    assert!(rt.state.search.focused);

    // Results that scroll by under a pointer at rest don't take the highlight.
    (0..9).for_each(|_| key(&mut rt, Key::PageUp));
    settle(&mut rt);
    let (x, y) = rt.find(&row(&rt, 4)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(highlighted(&rt), 4);
    (0..9).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert_eq!(highlighted(&rt), last);

    // Typing on starts at the first result again. The pointer takes the highlight along.
    write(&mut rt, "e");
    assert_eq!(highlighted(&rt), 0);
    let (x, y) = rt.find(&row(&rt, 2)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(highlighted(&rt), 2);
    let chosen = rt.state.found()[2].hub;
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, rt.state.searching(), rt.state.search.focused), (chosen, false, false));

    let mut rt = search("caps lock");
    let at = rt.state.found().iter().position(|f| f.key.as_deref() == Some("input.caps_lock")).unwrap();
    (0..at).for_each(|_| key(&mut rt, Key::Down));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, rt.state.sought.as_deref()), (Hub::Input, Some("input.caps_lock")));

    // Nothing found, nothing to open.
    let mut rt = search("zzz");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Home);
}

/// The page of a result is never cut off. Pointing at one tells the section it had no room for.
#[test]
fn where_a_result_is_can_be_read() {
    let mut short = 0;
    for query in ["wi", "s", "layout", "display", "battery"] {
        let mut rt = app(AppState::default(), (1040.0, 900.0));
        press(&mut rt, "search");
        write(&mut rt, query);
        settle(&mut rt);
        let lines: Vec<_> =
            rt.elements().into_iter().filter(|e| e.path.ends_with(" page") && e.text.is_some()).collect();
        assert!(!lines.is_empty(), "{query}");
        for line in lines {
            let words = line.text.unwrap();
            let needs = rune::text::advance(&words, atmos::theme::type_::CAPTION);
            assert!(needs <= line.rect[2] + 0.5, "“{words}” needs {needs} of {}", line.rect[2]);
            if words == "Windows" && short == 0 {
                short += 1;
                rt.pointer_move(line.rect[0] + 5.0, line.rect[1] + 5.0);
                settle(&mut rt);
                let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
                assert!(tip.as_ref().is_some_and(|tip| tip.starts_with("Windows / ")), "{tip:?}");
            }
        }
    }
    assert_eq!(short, 1, "every one fits");
}

/// The name of a setting is there in full, on two lines if it takes them.
#[test]
fn long_names_are_found_in_full() {
    let label = |rt: &Runtime<AppState>, name: &str| {
        let all = rt.elements().into_iter();
        all.filter(|e| e.path.ends_with(" label")).find(|e| e.text.as_deref() == Some(name)).expect(name).rect
    };
    let mut rt = app(AppState::default(), (1040.0, 900.0));
    press(&mut rt, "search");
    write(&mut rt, "opacity");
    settle(&mut rt);
    let [_, y, w, h] = label(&rt, "Opacity of other windows");
    let font = atmos::theme::type_::BODY;
    assert!(rune::text::advance("Opacity of other windows", font) > w, "it fits on one line");
    assert!(h > 1.5 * font.size && h < 4.0 * font.size, "{h} high");
    // Where it is comes below all of it.
    let under = rt.elements().into_iter().filter(|e| e.path.ends_with(" page") && e.rect[1] >= y);
    let next = under.map(|e| e.rect[1]).fold(f32::MAX, f32::min);
    assert!(next >= y + h - 0.5, "{next} is over {}", y + h);
}

/// Results say whether they are a page or a setting and where it is, and how many there are.
#[test]
fn search_results_say_what_they_are() {
    let search = |query: &str| {
        let mut rt = app(AppState::default(), (1040.0, 720.0));
        press(&mut rt, "search");
        write(&mut rt, query);
        settle(&mut rt);
        rt
    };
    let said = |rt: &Runtime<AppState>, what: &str| rt.accessibility_json().to_string().contains(what);
    let group = |rt: &Runtime<AppState>, name: &str| {
        rt.elements().iter().any(|e| e.path.ends_with(&format!("/found {name}")) && e.rect[3] > 20.0)
    };

    let rt = search("bluetooth");
    assert!(group(&rt, "Pages") && group(&rt, "Settings"));
    assert!(said(&rt, ", in Bluetooth / Bluetooth adapter"), "it is heard in full");
    assert!(said(&rt, &format!("{} results", rt.state.found().len())));
    assert!(!texts(&rt).iter().any(|t| t.contains("best matches")));

    let rt = search("caps lock");
    assert!(!group(&rt, "Pages") && group(&rt, "Settings"), "a heading over nothing");
    let rt = search("zzz");
    assert!(!group(&rt, "Pages") && !group(&rt, "Settings") && said(&rt, "Nothing matches"));
    // It says so when there would be more.
    assert!(texts(&search("s")).iter().any(|t| t.contains("best matches")));
}

/// Pressing a row takes focus from the empty search field, which must not fold the sidebar away
/// before the release lands.
#[test]
fn a_page_opens_from_the_sidebar_search_unfolded() {
    let mut rt = app(AppState::default(), (600.0, 720.0));
    press(&mut rt, "search-open");
    let [x, y, w, h] = rt.elements().into_iter().find(|e| e.path.ends_with("nav-windows")).unwrap().rect;
    assert!(w > 150.0, "the sidebar did not unfold: {w}");
    let (x, y) = (x + w * 0.75, y + h / 2.0);
    rt.pointer_down(x, y);
    settle(&mut rt);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Windows);
}

/// In a narrow window the search opens over the page, which stays as it is, and leaves it again when
/// it is done, or when somebody goes on with the page.
#[test]
fn a_search_leaves_a_narrow_page_as_it_is() {
    let places = |rt: &Runtime<AppState>| {
        let of = rt.elements().into_iter().filter(|e| e.path.contains("/page-gutter/"));
        of.map(|e| (e.path, e.rect)).collect::<Vec<_>>()
    };
    let bar = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/sidebar") && !e.exiting).unwrap().rect
    };
    let open = || {
        let mut rt = app(machine(Hub::Home), (600.0, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        let before = places(&rt);
        press(&mut rt, "search-open");
        write(&mut rt, "volume");
        assert!(bar(&rt)[2] > 150.0 && rt.state.search.focused);
        assert_eq!(places(&rt), before, "the page moved");
        rt
    };

    let mut rt = open();
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(bar(&rt)[2] < 100.0 && rt.state.search_query.is_empty());

    // A press beside it only closes it.
    let mut rt = open();
    let [x, y, w, h] = rt.elements().into_iter().find(|e| e.path.ends_with("quick audio.muted")).unwrap().rect;
    rt.pointer_down(x + w - 8.0, y + h / 2.0);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x + w - 8.0, y + h / 2.0);
    settle(&mut rt);
    assert!(bar(&rt)[2] < 100.0 && rt.state.metrics.unsent.is_empty());

    // So does Tab, when it reaches the page.
    let mut rt = open();
    for _ in 0..3 {
        key(&mut rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(&mut rt);
    }
    assert!(bar(&rt)[2] < 100.0 && rt.elements().iter().any(|e| e.focused));
}

/// Whatever search leads to is there on its page.
#[test]
fn what_search_finds_is_on_its_page() {
    for query in ["accent", "palette", "cpu", "wifi", "avatar", "uninstall", "gpu", "resolution", "rotate"] {
        for found in atmos::pages::find(query) {
            let Some(row) = found.place().map(|key| key.replace('/', "∕")) else { continue };
            let rt = app(machine(found.hub), (1040.0, 900.0));
            let there = rt.elements().iter().any(|e| e.path.ends_with(&format!("/{row}")));
            assert!(there, "{query}: {:?} has no {row}", found.hub);
        }
    }
}

/// And to what they had searched a list for. A page that is opened anew has none of it.
#[test]
fn going_back_leads_to_the_search_in_a_list() {
    let list = "list software.packages";
    let row = |i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"});
    let rows: Vec<_> = (0..300).map(row).collect();
    let packages: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    let mut s = machine(Hub::Software);
    s.metrics.put(Metric::SoftwarePackages, packages.clone());
    let mut rt = app(s, (1040.0, 1000.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).contains(&what.into());

    press(&mut rt, list);
    write(&mut rt, "package-29");
    settle(&mut rt);
    assert!(says(&rt, "11 of 300"));
    press(&mut rt, "nav-sound");
    assert!(rt.state.fields.is_empty());
    press(&mut rt, "back");
    rt.state.metrics.put(Metric::SoftwarePackages, packages.clone());
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "11 of 300") && says(&rt, "package-29"));
    assert!(!rt.state.fields[list].focused, "the keyboard is not in it");
    // It is taken back like any other.
    press(&mut rt, "clear");
    assert!(!says(&rt, "11 of 300"));

    write(&mut rt, "package-29");
    press(&mut rt, "nav-sound");
    press(&mut rt, "nav-software");
    assert_eq!(rt.state.typed(list), "");
}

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

/// A page opened for one of its rows ends up at it, also when the lists above come only afterwards.
#[test]
fn a_page_stays_at_what_it_was_opened_for() {
    let place = |rt: &Runtime<AppState>, row: &str| {
        let on_page = |path: &str| path.contains("/hub-") && path.ends_with(&format!("/{row}"));
        rt.elements().into_iter().find(|e| on_page(&e.path)).map(|e| e.rect[1]).unwrap()
    };
    let opened = |s: AppState, row: &'static str| {
        let mut rt = app(s, (1040.0, 700.0));
        rt.poll = Some(atmos::live::poll);
        rt.update(move |s, _| s.scroll_to = Some(row.into()));
        settle(&mut rt);
        rt
    };
    let read = |rt: &mut Runtime<AppState>, hub: Hub| {
        rt.update(move |s, _| s.metrics = machine(hub).metrics);
        settle(rt);
    };
    let never = || AppState::default().prefs;
    for (hub, row) in [
        (Hub::Monitor, "history.collecting"),
        (Hub::Workspaces, "workspaces.back_and_forth"),
        (Hub::Sentinel, "section-2"),
        (Hub::Appearance, "appearance.font"),
    ] {
        let mut rt = opened(unread(hub, never()), row);
        read(&mut rt, hub);
        let (at, end) = (place(&rt, row), 700.0 - 60.0);
        assert!((0.0..end).contains(&at), "{row} is at {at}");
        let page = rt.state.scrolled.get()[0];
        assert!(page > 0.0, "{row} needs no scrolling");
    }

    // Whoever scrolls meanwhile stays where they are.
    let mut rt = opened(unread(Hub::Monitor, never()), "history.collecting");
    rt.wheel(700.0, 400.0, 2000.0);
    settle(&mut rt);
    let was = rt.state.scrolled.get()[0];
    read(&mut rt, Hub::Monitor);
    assert_eq!(rt.state.scrolled.get()[0], was);
    assert_eq!(rt.state.scroll_to, None);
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
        s.search_query = query.into();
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
    s.prefs.missing.insert("battery.charge_limit".into(), "no battery".into());
    s.prefs.missing.insert("audio.volume".into(), "pactl is not installed".into());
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
        rt.state.search_query = "battery level".into();
        rt.state.found().iter().filter(|found| found.name() == "Battery level").count()
    };
    assert_eq!(levels(&mut rt), 2);
    rt.state.metrics.put(Metric::BatteryCharge, reading(State::Unavailable, []));
    assert_eq!(levels(&mut rt), 1);
    // The page with the limit was never open, but another told of the battery.
    let none = Reading { reason: Some("no battery".into()), ..reading(State::Unavailable, []) };
    rt.state.metrics.put(Metric::BatteryCharge, none);
    rt.state.search_query.clear();
    rt.state.prefs.missing.remove("battery.charge_limit");
    assert_eq!(below(&mut rt, "limit charging", "battery.charge_limit").0, "No battery");
    // Without a touchpad there is no swiping on it, on whichever page that was told.
    rt.state.search_query.clear();
    rt.state.metrics.put(Metric::InputDevices, Reading::default());
    rt.state.prefs.missing.insert("input.tap_to_click".into(), "no touchpad".into());
    assert_eq!(below(&mut rt, "swipe", "workspaces.swipe").0, "No touchpad");
    // The search reads the devices, and not that setting.
    let mouse = json!({"state": "ok", "at": 1, "rows": [{"id": "a", "name": "A", "kind": "Mouse"}]});
    rt.state.metrics.put(Metric::InputDevices, serde_json::from_value(mouse).unwrap());
    rt.state.metrics.put(Metric::WorkspacesSwipe, Reading::default());
    rt.state.prefs.missing.clear();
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
    let row = |i: usize| json!({"id": format!("{i}"), "keys": "Super + V", "does": if i == 30 { "Lantern picker".into() } else { format!("Thing {i}") }, "also": ""});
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
    assert_eq!(rt.state.search_query, "printer");
    press(&mut rt, "search-again");
    assert!(rt.state.search_query.is_empty() && rt.state.search.focused);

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

/// Search finds what has a name on this machine, and opens it where it is.
#[test]
fn search_finds_things_by_name() {
    let mut s = machine(Hub::Home);
    let row = |i: usize| json!({"name": format!("unit-{i:02}.service"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: (0..80).map(row).collect(), ..reading(State::Ok, []) });
    let device = |name: &str, i: usize| json!({"address": format!("00:0{i}"), "name": name, "kind": "headset", "connected": false, "battery": null});
    let rows = vec![device("Blue Sky", 1), device("Ann’s WH-1000XM4", 2)];
    s.metrics.put(Metric::BluetoothDevices, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 700.0));
    let search = |rt: &mut Runtime<AppState>, query: &str| {
        press(rt, "search");
        write(rt, query);
        rt.state.found().iter().filter_map(|f| Some((f.hub, f.thing.as_ref()?.name.clone()))).collect::<Vec<_>>()
    };
    // It is written as one likes, and is told with where it is.
    assert_eq!(search(&mut rt, "wh1000"), [(Hub::Bluetooth, "Ann’s WH-1000XM4".into())]);
    assert!(texts(&rt).contains(&"On this machine".into()), "{:?}", texts(&rt));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Bluetooth);
    assert_eq!(rt.state.sought.as_deref(), Some("list bluetooth.devices 00:02"));

    // One far down a long list is there too, and that list says why it is short.
    assert_eq!(search(&mut rt, "unit-77"), [(Hub::Services, "unit-77".into())]);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.typed("list services.user"), "unit-77");
    let [_, y, _, h] = rect_of(&rt, "/list services.user unit-77.service");
    assert!(y > 0.0 && y + h < 700.0, "it is in sight");

    // What has all the words comes before settings that have some.
    rt.state.clear_search();
    assert_eq!(atmos::pages::find("sky input").len().min(1), 1);
    assert!(search(&mut rt, "sky input").is_empty() && !rt.state.found().is_empty());
    rt.state.clear_search();
    let apps =
        vec![json!({"id": "a", "name": "Sky Input", "comment": "", "source": "", "icon": "", "at_login": false})];
    rt.state.metrics.put(Metric::AppsInstalled, Reading { rows: apps, ..reading(State::Ok, []) });
    assert_eq!(search(&mut rt, "sky input"), [(Hub::Applications, "Sky Input".into())]);
    assert_eq!(rt.state.found().len(), 1);
    // So does what is spelled like that: "latte" is no slip in "latest".
    rt.state.clear_search();
    assert!(!atmos::pages::find("latte").is_empty());
    assert_eq!(search(&mut rt, "latte"), [(Hub::Appearance, "Catppuccin Latte".into())]);
    assert_eq!(rt.state.found().len(), 1);

    // A coding agent is an app that opens, and is connected on a page of its own. A VPN has the name it was given.
    let agent = json!({"id": "agy", "name": "Antigravity", "icon": "", "connected": false, "can_connect": true});
    rt.state.metrics.put(Metric::AgentsInstalled, Reading { rows: vec![agent], ..reading(State::Ok, []) });
    let app = json!({"id": "agy", "name": "Antigravity", "comment": "", "source": "", "icon": "", "at_login": false});
    rt.state.metrics.put(Metric::AppsInstalled, Reading { rows: vec![app], ..reading(State::Ok, []) });
    let vpn = json!({"id": "0a", "name": "Harbour Office", "kind": "VPN", "on": false});
    rt.state.metrics.put(Metric::NetworkVpns, Reading { rows: vec![vpn], ..reading(State::Ok, []) });
    rt.state.clear_search();
    let both = [(Hub::Applications, "Antigravity".into()), (Hub::Agentic, "Antigravity".into())];
    assert_eq!(search(&mut rt, "antigrav"), both);
    rt.state.clear_search();
    assert_eq!(search(&mut rt, "harbour"), [(Hub::Network, "Harbour Office".into())]);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.sought.as_deref(), Some("list network.vpns 0a"));

    // One letter would find too many, and a page still comes first.
    rt.state.clear_search();
    assert!(search(&mut rt, "u").is_empty());
    rt.state.clear_search();
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(search(&mut rt, "blue"), [(Hub::Bluetooth, "Blue Sky".into())]);
    assert_eq!(rt.state.found()[0], atmos::pages::Found::page(Hub::Bluetooth));
}

/// The lists that search goes through are only read while somebody searches.
#[test]
fn a_search_reads_what_it_needs() {
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    let reads = |rt: &Runtime<AppState>| rt.state.followed_metrics().contains(&Metric::ServicesSystem);
    assert!(!reads(&rt));
    press(&mut rt, "search");
    assert!(reads(&rt), "from the moment it has the focus");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!reads(&rt));
}

/// Search finds a theme by its name, also one that the page doesn't show at first, and doesn't put
/// it on by itself.
#[test]
fn search_finds_a_theme() {
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "search");
    // From here on they are read.
    let row = |i: usize| json!({"slug": format!("theme-{i}"), "name": format!("Number{i} Night"), "dark": true, "own": false, "background": "#1a1b26", "foreground": "#a9b1d6", "accent": null});
    let themes = Reading { rows: (0..30).map(row).collect(), ..reading(State::Ok, []) };
    rt.state.metrics.put(Metric::AppearanceThemes, themes);
    write(&mut rt, "number27");
    let row = rt.state.found()[0].row();
    assert!(rect_of(&rt, &format!("/{row}/icon/accent"))[2] > 0.0, "it shows its colors");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Appearance);
    rt.state.metrics.put(Metric::AppearanceTheme, single(State::Ok, Value::Text("theme-0".into())));
    rt.invalidate();
    settle(&mut rt);
    let [_, y, _, h] = rect_of(&rt, "/theme-theme-27");
    assert!(y > 0.0 && y + h < 700.0, "its card is in sight: {y}, {h}");
    assert!(rt.state.metrics.attempt(Metric::AppearanceTheme).is_none());
}

/// What search opened can be changed right away with the keyboard, also when it has yet to be read.
#[test]
fn what_search_opens_has_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string())
    };
    let opens = [
        ("inner gaps", Hub::Windows, "windows.gaps_in-slider"),
        ("sys-ok", Hub::Services, "list services.system sys-ok.service button 0"),
        ("latte", Hub::Appearance, "theme-catppuccin-latte"),
        ("dark mode", Hub::Appearance, "appearance.dark"),
        ("orientation portrait", Hub::Displays, "list displays.connected eDP-1 Rotation-trigger"),
    ];
    for (asked, hub, control) in opens {
        for (width, read) in [(1040.0, true), (600.0, true), (1040.0, false), (600.0, false)] {
            // On the page itself, all of it is known already.
            let mut rt = app(machine(if read { hub } else { Hub::Home }), (width, 700.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            let known = machine(hub);
            let put = |rt: &mut Runtime<AppState>, metrics: &[Metric]| {
                for metric in metrics {
                    rt.state.metrics.put(*metric, known.metrics.get(*metric).clone());
                }
                rt.invalidate();
                settle(rt);
            };
            key(&mut rt, Key::Text("/".into()));
            settle(&mut rt);
            put(&mut rt, &atmos::pages::THINGS);
            write(&mut rt, asked);
            let found = rt.state.found()[0].clone();
            assert_eq!(found.hub, hub, "{asked}");
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            if !read {
                // Nothing else on the page has to be there.
                put(&mut rt, &found.metrics());
            }
            assert_eq!(focused(&rt).as_deref(), Some(control), "{asked} at {width}, read before: {read}");
            assert_eq!((&rt.state.landing, rt.state.search.focused), (&Some(Landing::Start), false));
            // Its ring shows once Return is let go, as Rune doesn't show it by itself.
            assert_eq!(rt.state.ringed, None);
            rt.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() });
            settle(&mut rt);
            assert_eq!(rt.state.ringed, Some(Ringed::Control(control.into())), "{asked}");
            // It goes with Tab, and when the pointer takes over.
            if read {
                key(&mut rt, Key::Tab);
                rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
                assert_ne!(focused(&rt).as_deref(), Some(control));
            } else {
                rt.pointer_move(300.0, 300.0);
            }
            settle(&mut rt);
            assert_eq!(rt.state.ringed, None, "{asked}");
        }
    }

    // Of a page it is what is first, with Tab. Escape leaves the focus nowhere.
    for (leaves, there, next) in [(Key::Escape, None, "search"), (Key::Enter, Some("landing"), "bluetooth.powered")] {
        let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "bluetooth");
        key(&mut rt, leaves);
        settle(&mut rt);
        assert_eq!((focused(&rt).as_deref(), rt.state.search.focused), (there, false));
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(focused(&rt).as_deref(), Some(next));
    }
}

/// The row that search opened a page for stands out, whatever kind it is.
#[test]
fn what_search_opens_is_marked() {
    use atmos::pages::{Drawing, Item};
    let mut plain = Vec::new();
    for hub in Hub::ALL {
        let mut rt = app(machine(*hub), (1040.0, 700.0));
        let rows = atmos::pages::of(*hub).iter().flat_map(|section| section.items).filter_map(|item| match item {
            Item::Set(metric, ..) | Item::With(metric, ..) => Some(metric.name().to_string()),
            Item::Run(run) => Some(run.call().key()),
            Item::Draw(Drawing::Accents, _) => Some(Metric::AppearanceAccent.name().into()),
            _ => None,
        });
        for key in rows {
            let end = format!("/{}", key.replace('/', "∕"));
            let filled = |rt: &Runtime<AppState>| {
                rt.elements().into_iter().find(|e| e.path.ends_with(&end)).map(|e| format!("{:?}", e.fill))
            };
            // What this machine lacks has no row.
            let Some(before) = filled(&rt) else { continue };
            rt.state.sought = Some(key.clone());
            rt.invalidate();
            settle(&mut rt);
            if filled(&rt).is_none_or(|now| now == before) {
                plain.push(key);
            }
            rt.state.sought = None;
            rt.invalidate();
            settle(&mut rt);
        }
    }
    assert!(plain.is_empty(), "{plain:?}");
}

/// What was looked for is marked, and nothing else: the row of what is wrong, or the title of a list
/// that was found as a whole.
#[test]
fn only_what_was_looked_for_is_marked() {
    let marked = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let fill = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).fill;
        let rows = ["nvme0n1", "sda", "sdc"].map(|name| fill(&format!("/list disks.drives {name}")));
        let title = fill("/section-1/heading");
        (rows.map(|row| row != rows[0]), title.a > 0.0, rows[0].a > 0.0)
    };
    // atmosd answers what the page asks for as it opens.
    let answer = |rt: &mut Runtime<AppState>| {
        let all = machine(Hub::Disks);
        for table in [Metric::DisksDrives, Metric::DisksMounted] {
            rt.state.metrics.put(table, all.metrics.get(table).clone());
        }
        rt.invalidate();
        settle(rt);
    };
    let mut rt = app(machine(Hub::Sentinel), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "list diagnostics.problems disk sda show");
    answer(&mut rt);
    assert_eq!(marked(&rt), ([false, true, false], false, false));

    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    rt.on_key = Some(atmos::ui::on_key);
    let words = |rt: &Runtime<AppState>| rect_of(rt, "/section-1/heading");
    let mut plain = app(machine(Hub::Disks), (1040.0, 900.0));
    settle(&mut plain);
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    write(&mut rt, "eject");
    key(&mut rt, Key::Enter);
    answer(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Disks);
    assert_eq!(marked(&rt), ([false, false, false], true, false));
    let (was, now) = (words(&plain), words(&rt));
    assert!((was[0] - 6.0 - now[0]).abs() < 0.6 && now[2] < 80.0, "{was:?} {now:?}");
    // The card below stays where it was.
    let card = |rt: &Runtime<AppState>| rect_of(rt, "/section-1/body");
    assert_eq!(card(&plain), card(&rt));
}

/// A space alone is no search: the field still says what it is for, and nothing moves. After a word it
/// finds the same, so what is highlighted stays.
#[test]
fn a_space_is_no_search() {
    let has = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.key.as_deref() == Some(key));
    let mut rt = app(machine(Hub::Services), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    let nav = |rt: &Runtime<AppState>| rect_of(rt, "/nav-services")[1];
    let was = nav(&rt);
    key(&mut rt, Key::Text("/".into()));
    settle(&mut rt);
    assert!(rt.state.search.focused);
    write(&mut rt, " ");
    assert_eq!((rt.state.search.text.as_str(), rt.state.search_query.as_str()), ("", ""));
    assert!(rt.state.search.focused && !has(&rt, "clear"));
    assert_eq!(nav(&rt), was, "the sidebar moved");
    write(&mut rt, "s");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    let on = rt.state.found_row.clone();
    assert!(on.is_some());
    write(&mut rt, " ");
    assert_eq!((rt.state.search_query.as_str(), &rt.state.found_row), ("s ", &on));
    write(&mut rt, "e");
    assert_eq!(rt.state.found_row, None);

    // In a list and in a menu.
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    settle(&mut rt);
    write(&mut rt, " ");
    assert!(rt.state.typed("menu-find").is_empty() && !has(&rt, "clear"));
    let mut s = machine(Hub::Services);
    let row = |i: usize| json!({"name": format!("unit{i:02}.service"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    let table = json!({"state": "ok", "at": 1, "rows": (0..40).map(row).collect::<Vec<_>>()});
    s.metrics.put(Metric::ServicesUser, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "list services.user");
    write(&mut rt, " ");
    assert!(rt.state.typed("list services.user").is_empty() && !has(&rt, "clear"));
    write(&mut rt, "7");
    assert!(rt.state.typed("list services.user") == "7" && has(&rt, "clear"));
}

/// Somebody also types what to do with a thing, or what kind of thing it is. That leads to the thing, unless a
/// setting is called so.
#[test]
fn things_are_found_with_what_to_do_with_them() {
    let mut s = machine(Hub::Home);
    let mut found = |query: &str| {
        s.search_query = query.into();
        let all = s.found().into_iter();
        all.map(|f| f.thing.map_or(f.label.to_string(), |thing| format!("*{}", thing.name))).collect::<Vec<_>>()
    };
    for (query, first) in [
        ("uninstall firefox", "*Firefox"),
        ("remove firefox", "*Firefox"),
        ("firefox app", "*Firefox"),
        ("switch to tokyo night", "*Tokyo Night"),
        ("tokyo night theme", "*Tokyo Night"),
        ("connect cafe", "*Cafe"),
        ("forget home attic", "*Home: attic"),
        ("remove night profile", "*Night"),
        ("forget headset", "*Headset"),
        ("disconnect headset", "*Headset"),
        ("firefox volume", "*Firefox"),
        ("mute mpv", "*mpv"),
        ("volume of mpv", "*mpv"),
        ("firefox's volume", "*Firefox"),
        // These are called so themselves.
        ("use night light", "Night light"),
        ("remove app", "Installed apps"),
        ("change theme", "Theme"),
        ("change keyboard", "Keyboard layout"),
        ("set volume", "Volume"),
        ("restart sound", "Restart audio"),
        ("delete a profile", "Saved profiles"),
    ] {
        assert_eq!(found(query)[0], first, "{query}: {:?}", found(query));
    }
    // What plays is found by its name, after the app, and where its volume is asked for.
    let places = |query: &str| {
        let mut s = machine(Hub::Home);
        s.search_query = query.into();
        s.found().iter().map(|f| f.hub).collect::<Vec<_>>()
    };
    assert_eq!(places("firefox"), [Hub::Applications, Hub::Sound]);
    assert_eq!(places("firefox volume"), [Hub::Sound]);
    assert_eq!(places("remove firefox"), [Hub::Applications]);
    // There are hundreds of services and shortcuts, with common words in their names.
    assert!(found("open terminal").iter().all(|name| !name.starts_with('*')), "{:?}", found("open terminal"));
}

/// A slip of the finger still finds what has a name of its own, in the sidebar and in a long list. What fits
/// as it was typed comes alone.
#[test]
fn a_typo_finds_names_too() {
    let mut s = machine(Hub::Software);
    let found = |s: &mut AppState, query: &str| {
        s.search_query = query.into();
        let all = s.found().into_iter();
        all.map(|f| f.thing.map_or(f.label.to_string(), |thing| format!("*{}", thing.name))).collect::<Vec<_>>()
    };
    // It is an app, and plays something.
    for query in ["firefox", "firefx", "fierfox"] {
        assert_eq!(found(&mut s, query), ["*Firefox", "*Firefox"], "{query}");
    }
    assert_eq!(found(&mut s, "catpuccin"), ["*Catppuccin Latte"]);
    assert_eq!(found(&mut s, "firefox browser"), ["Browser", "*Firefox", "*Firefox"]);
    assert_eq!(found(&mut s, "fonts")[0], "Font");
    // Two slips are another word, and what is found needs no guess.
    assert!(found(&mut s, "fxrefax").is_empty());
    assert!(found(&mut s, "volume").iter().all(|name| !name.starts_with('*')));
    s.search_query.clear();

    let names = [
        "firefox",
        "firewalld",
        "gimp",
        "htop",
        "inkscape",
        "jq",
        "krita",
        "less",
        "mpv",
        "nano",
        "openssh-askpass",
        "perl",
    ];
    let row = |name: &&str| json!({"name": name, "version": "1", "about": "", "size": 1.0, "source": ""});
    let rows: Vec<_> = names.iter().map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1600.0));
    for (query, want) in [
        ("fire", vec!["firefox", "firewalld"]),
        ("inkscpae", vec!["inkscape"]),
        ("opnessh-ask", vec!["openssh-askpass"]),
        ("++", vec![]),
        ("zzzzzz", vec![]),
    ] {
        *rt.state.field("list software.packages") = rune::TextEdit::new(query);
        rt.invalidate();
        settle(&mut rt);
        let all = texts(&rt);
        let shown: Vec<_> = names.iter().filter(|name| all.iter().any(|t| t == *name)).copied().collect();
        assert_eq!(shown, want, "{query}");
    }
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
        assert!(!rt.state.searching() && !rt.state.search.focused);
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

/// What is called what is asked for comes before settings that only tell of it, and after those that are
/// called so themselves. The arrows go through the results as they are listed.
#[test]
fn a_name_comes_before_a_description() {
    let row = |id: &str, does: &str| json!({"id": id, "keys": id, "does": does, "also": ""});
    let rows = vec![row("Super + W", "Close window"), row("Super + L", "Lock system"), row("Super + V", "Volume up")];
    let mut s = machine(Hub::Home);
    s.metrics.put(Metric::KeysShortcuts, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    for (query, first) in
        [("close", true), ("close window", true), ("lock", false), ("volume", false), ("sound volume", false)]
    {
        press(&mut rt, "search");
        write(&mut rt, query);
        let found = rt.state.found();
        assert_eq!(found[0].is_shortcut(), first, "{query}: {}", found[0].name());
        // They are below each other in this order.
        let tops: Vec<_> = found.iter().map(|f| rect_of(&rt, &format!("/{}", f.row()))[1]).collect();
        assert!(tops.is_sorted(), "{query}: {tops:?}");
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

/// All keys of a shortcut can be read in the sidebar, and a single one says that it is a key.
#[test]
fn a_shortcut_found_shows_all_its_keys() {
    let row = |keys: &str, does: &str| json!({"id": keys, "keys": keys, "does": does, "also": ""});
    let long = "Super + Ctrl + Alt + Shift + Space";
    let rows = vec![row(long, "Clipboard menu"), row("AudioRaiseVolume", "Clipboard louder")];
    for window in [(1040.0, 900.0), (560.0, 480.0)] {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let mut rt = app(s, window);
        rt.on_key = Some(atmos::ui::on_key);
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "clipboard");
        let all = rt.elements();
        let of = |what: &str| all.iter().find(|e| e.text.as_deref() == Some(what)).unwrap_or_else(|| panic!("{what}"));
        let (keys, one) = (of(long).rect, of("Volume up key").rect);
        let needs = rune::text::advance(long, atmos::theme::type_::CAPTION);
        // Over a narrow page the search is wide enough for it.
        let lines = if window.0 > 760.0 { 2.0 } else { 1.0 };
        assert_eq!(needs > keys[2], lines == 2.0, "{window:?}: {needs} in {keys:?}");
        assert!((keys[3] / one[3] - lines).abs() < 0.2, "{keys:?} {one:?}");
    }
}

/// Services come after what is looked for more often, and don't take its room.
#[test]
fn services_come_last() {
    let mut s = machine(Hub::Home);
    let service = |i: usize| json!({"name": format!("volume-monitor-{i}.service"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: (0..12).map(service).collect(), ..reading(State::Ok, []) });
    let keys = vec![json!({"id": "Super + U", "keys": "Super + U", "does": "Turn the volume up", "also": ""})];
    s.metrics.put(Metric::KeysShortcuts, Reading { rows: keys, ..reading(State::Ok, []) });
    let app_row = json!({"id": "a", "name": "Loud Volume", "comment": "", "source": "", "icon": "", "at_login": false});
    s.metrics.put(Metric::AppsInstalled, Reading { rows: vec![app_row], ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1200.0));
    for (query, first) in [("volume", "Volume"), ("volume monitor", "volume-monitor-0")] {
        press(&mut rt, "search");
        write(&mut rt, query);
        let found = rt.state.found();
        assert_eq!(found[0].name(), first, "{query}");
        assert_eq!(found.iter().filter(|f| f.is_service() && !f.is_all()).count(), 4, "{query}");
        // They are below each other in this order.
        let tops: Vec<_> = found.iter().map(|f| rect_of(&rt, &format!("/{}", f.row()))[1]).collect();
        assert!(tops.is_sorted(), "{query}: {tops:?}");
        if query == "volume" {
            let names: Vec<_> = found.iter().filter(|f| f.thing.is_some()).map(|f| f.name()).collect();
            assert_eq!(names[..3], ["Loud Volume", "Turn the volume up", "volume-monitor-0"]);
        }
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

/// Where a list has more than the sidebar tells, a last row leads to all of them, and says how many. The
/// search goes on there, with the mouse and with the keyboard.
#[test]
fn a_group_that_is_cut_leads_to_all() {
    let service = |name: String, about: &str| json!({"name": name, "about": about, "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    let mut rows: Vec<_> = (10..22).map(|i| service(format!("cloud-{i}.service"), "")).collect();
    // The list also looks at what is told of them.
    rows.push(service("other.service".into(), "Keeps the cloud tidy"));
    for keyboard in [false, true] {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::ServicesUser, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, "search");
        write(&mut rt, "cloud");
        settle(&mut rt);
        let found = rt.state.found();
        assert_eq!(found.iter().filter(|f| f.is_service() && !f.is_all()).count(), 4);
        let all = found.iter().find(|f| f.is_all()).expect("no way to all");
        assert_eq!(all.name(), "Show all 13");
        // The heading says that these are services, so each only says which.
        let all_texts = texts(&rt);
        assert_eq!(all_texts.iter().filter(|t| *t == "Your services").count(), 5, "{all_texts:?}");
        assert!(!all_texts.iter().any(|t| t.starts_with("Services /")), "{all_texts:?}");
        if keyboard {
            for _ in 0..found.iter().position(Found::is_all).unwrap() {
                key(&mut rt, Key::Down);
            }
            key(&mut rt, Key::Enter);
        } else {
            press(&mut rt, &all.row());
        }
        settle(&mut rt);
        assert_eq!((rt.state.active_hub, rt.state.search_query.as_str()), (Hub::Services, ""));
        assert_eq!(rt.state.typed("list services.user"), "cloud");
        assert!(texts(&rt).contains(&"13 of 13".into()), "{:?}", texts(&rt));
        // More can be typed at once.
        write(&mut rt, "-21");
        assert_eq!(rt.state.typed("list services.user"), "cloud-21", "keyboard: {keyboard}");

        // The second list is far down. What it has is in sight, not only its search.
        rt.state.metrics.put(Metric::ServicesSystem, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        press(&mut rt, "search");
        write(&mut rt, "cloud");
        settle(&mut rt);
        let found = rt.state.found();
        let system = found.iter().rfind(|f| f.is_all()).unwrap();
        assert_eq!(system.section, "System services");
        press(&mut rt, &system.row());
        settle(&mut rt);
        let [_, y, _, h] = rect_of(&rt, "/list services.system cloud-12.service");
        assert!(y > 60.0 && y + h < 900.0, "keyboard: {keyboard}: {y}");

        // With no more than are told there is no such row.
        press(&mut rt, "search");
        write(&mut rt, "cloud-21");
        assert!(!rt.state.found().iter().any(Found::is_all));
    }
}

/// What was looked for is in the middle of the window, with what is around it, unless the page ends
/// before that. What is higher than the window is seen from its start.
#[test]
fn what_was_looked_for_is_in_the_middle() {
    let mut ends = 0;
    for size in [(1040.0, 900.0), (560.0, 420.0)] {
        for (hub, query, end) in [
            (Hub::Windows, "tiling layout", "windows.layout"),
            (Hub::Windows, "blur strength", "windows.blur_size"),
            (Hub::Windows, "inner gaps", "windows.gaps_in"),
        ] {
            let mut rt = app(machine(hub), size);
            rt.poll = Some(atmos::live::poll);
            rt.state.search_query = query.into();
            let found = rt.state.found().into_iter().find(|f| f.key.as_deref() == Some(end)).unwrap();
            rt.update(|s, _| s.go(&found));
            settle(&mut rt);
            let all = rt.elements();
            let [_, top, _, height] = all.iter().find(|e| e.path.ends_with("/page-scroll-windows")).unwrap().rect;
            let [_, y, _, h] = rect_of(&rt, end);
            let (middle, at) = (top + height / 2.0, y + h / 2.0);
            let [scrolled, most] = rt.state.scrolled.get();
            // Below the middle where there is no more to scroll to, above it where nothing is above.
            let is_end = at > middle && scrolled > most - 1.0 || at < middle && scrolled < 1.0;
            assert!(is_end || (middle - at).abs() < 2.0, "{size:?}, {query}: at {at}, the middle is at {middle}");
            ends += usize::from(is_end);
        }
    }
    assert!(ends <= 3, "{ends} of 6 are at an end");
    let mut rt = app(machine(Hub::Appearance), (1040.0, 420.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.search_query = "theme".into();
    let found = rt.state.found().into_iter().find(|f| f.key.as_deref() == Some("themes")).unwrap();
    rt.update(|s, _| s.go(&found));
    settle(&mut rt);
    let page = rect_of(&rt, "/page-scroll-appearance");
    assert!(rect_of(&rt, "/themes")[1] >= page[1]);
}

/// Return pressed twice in the search opens what was found, and doesn't press what has the focus there:
/// that would restart a service.
#[test]
fn pressing_return_twice_presses_nothing_on_the_page() {
    let mut rt = app(machine(Hub::Services), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "search");
    write(&mut rt, "usr-ok");
    let work = |rt: &Runtime<AppState>| {
        let restart = Call::new(Action::ServicesRestart).with("name", "usr-ok.service").with("user", true);
        rt.state.metrics.work(&restart.key()).is_some()
    };
    key(&mut rt, Key::Enter);
    (0..12).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let focus = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path);
    let on = focus(&rt).unwrap();
    assert!(on.ends_with("usr-ok.service button 0"), "{on}");
    key(&mut rt, Key::Enter);
    (0..3).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert!(!work(&rt), "it was restarted");
    assert_eq!(focus(&rt).unwrap(), on);

    settle(&mut rt);
    key(&mut rt, Key::Enter);
    assert!(work(&rt), "it can't be pressed any more");
}

/// A page that isn't found by its name says what it is found by: "blur" is one of the things on Windows. What
/// is too long for the sidebar is cut down to that. One found by its name needs no reason.
#[test]
fn a_page_found_says_why() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    for (query, page, why) in [
        ("blu", "windows", Some("Blur")),
        ("blu", "bluetooth", None),
        ("wifi", "network", Some("Wi-Fi")),
        ("temperatures", "monitor", Some("Temperatures")),
        ("updates", "software", Some("Updates")),
        ("memory", "tweaks", Some("Kernel and memory settings.")),
        ("earbuds", "bluetooth", Some("Pair and connect Bluetooth devices.")),
        ("windows", "windows", None),
        ("windows blur", "windows", Some("Blur")),
    ] {
        press(&mut rt, "search");
        write(&mut rt, query);
        let row = format!("/nav-{page}");
        let about = rt.elements().into_iter().find(|e| e.path.contains(&row) && e.path.ends_with(" about"));
        assert_eq!(about.as_ref().and_then(|e| e.text.clone()).as_deref(), why, "{query}");
        if let Some(about) = about {
            // Within its row.
            let ([_, top, _, high], [_, y, _, h]) = (rect_of(&rt, &row), about.rect);
            assert!(y >= top && y + h <= top + high, "{query}: {:?} in {top} {high}", about.rect);
        }
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
        assert!(!rt.elements().iter().any(|e| e.path.ends_with(" about")), "{query}");
    }
}

/// So does a setting that is found by the line below its name. Its tooltip has all of that, and where it is.
#[test]
fn a_setting_found_says_why() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    for (query, key, why) in [
        ("evening", "displays.night_light", "…your eyes in the evening"),
        ("programs", "tweaks.swappiness", "…values keep programs in…"),
        ("programs", "power.lock", "Your programs keep running"),
        // By its section, which has no room beside the page.
        ("effects", "windows.shadow", "Layout and effects"),
        // By its name.
        ("swappiness", "tweaks.swappiness", "Tweaks"),
        ("updates", "system.restart_needed", "System / Updates"),
        // By another name, which stands nowhere.
        ("clock", "system.formats", "System / Time and region"),
    ] {
        press(&mut rt, "search");
        write(&mut rt, query);
        let below = rt.elements().into_iter().find(|e| e.path.contains(key) && e.path.ends_with(" page"));
        let below = below.unwrap_or_else(|| panic!("{query}: {:?}", rt.state.found()));
        assert_eq!(below.text.as_deref(), Some(why), "{query}");
        assert!(below.rect[2] <= 154.0, "{query}: {:?}", below.rect);
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

/// Over a narrow page the search takes no room from it, so it is wider than the sidebar and says in full why
/// something was found. The page is still to be seen beside it.
#[test]
fn a_search_over_the_page_says_more() {
    let why = |width: f32| {
        let mut rt = app(machine(Hub::Home), (width, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "wall");
        let [x, _, w, _] = rect_of(&rt, "/sidebar");
        assert!(x == 0.0 && w <= 0.6 * width, "{width}: {w}");
        let all = rt.elements();
        let row = all.iter().find(|e| e.text.as_deref() == Some("Background")).unwrap();
        let labels = row.path.rsplit_once('/').unwrap().0;
        let below = all.iter().filter(|e| e.path.starts_with(labels)).filter_map(|e| e.text.clone()).nth(1);
        (w, below.unwrap())
    };
    let ((narrow, whole), (wide, cut)) = (why(560.0), why(1040.0));
    assert!(narrow > wide + 100.0);
    assert!(cut.ends_with('…') && whole.len() > cut.len() && !whole.ends_with('…'), "{cut:?}, {whole:?}");
}

/// The names on this machine are kept from one frame to the next, but no longer than they are true. A slip at
/// the start of one is understood too.
#[test]
fn names_are_found_as_they_are_now() {
    let mut s = machine(Hub::Home);
    let install = |s: &mut AppState, names: &[&str]| {
        let app = |name| json!({"id": name, "name": name, "comment": "", "source": "", "icon": "", "at_login": false});
        let rows = names.iter().map(app).collect();
        s.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    };
    let found = |s: &mut AppState, query: &str| {
        s.search_query = query.into();
        s.found().iter().map(|f| f.name().to_string()).collect::<Vec<_>>()
    };
    s.metrics.put(Metric::AudioPrograms, reading(State::Ok, []));
    install(&mut s, &["Firefox", "Spotify"]);
    for query in ["firefox", "fierfox", "frefox", "ifrefox"] {
        assert_eq!(found(&mut s, query), ["Firefox"], "{query}");
    }
    assert_eq!(found(&mut s, "psotify"), ["Spotify"]);
    install(&mut s, &["Spotify"]);
    assert!(found(&mut s, "firefox").is_empty(), "it is gone");
    install(&mut s, &["Spotify", "Firefox"]);
    assert_eq!(found(&mut s, "firefox"), ["Firefox"]);
    // What isn't there is nothing else.
    for query in ["hotspot", "printer", "kubernetes"] {
        assert!(found(&mut s, query).is_empty(), "{query}: {:?}", s.found().len());
    }
}

/// The shortcuts of the window itself stand below those of the desktop, so their key leads down to them, also
/// while the others have yet to be read. Search finds them by what they do and by their keys.
#[test]
fn the_shortcuts_of_the_window_are_found() {
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    rt.key(KeyEvent { key: Key::Command('/'), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
    settle(&mut rt);
    let row = |i: usize| json!({"id": format!("k{i}"), "keys": format!("Super + F{i}"), "does": format!("Thing {i}"), "also": ""});
    let table = Reading { rows: (1..12).map(row).collect(), ..reading(State::Ok, []) };
    rt.state.metrics.put(Metric::KeysShortcuts, table);
    rt.invalidate();
    settle(&mut rt);
    let heading = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Atmos shortcuts")).unwrap().rect;
    assert!(heading[1] > 0.0 && heading[1] < 600.0, "{heading:?}");

    for (asked, name) in [("ctrl+z", "Undo the last change"), ("next page", "Next page")] {
        rt.state.search_query = asked.into();
        let found = rt.state.found().into_iter().find(|f| f.name() == name).unwrap_or_else(|| panic!("{asked}"));
        assert!(found.is_shortcut());
        rt.state.go(&found);
        rt.invalidate();
        settle(&mut rt);
        let row = rt.elements().into_iter().find(|e| e.text.as_deref() == Some(name)).unwrap().rect;
        assert!(row[1] > 40.0 && row[1] + row[3] < 700.0, "{asked}: {row:?}");
    }

    // The search on the page looks through both.
    let mut rt = app(rt.state, (1040.0, 1600.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    press(&mut rt, "list keys.shortcuts");
    write(&mut rt, "undo");
    settle(&mut rt);
    assert!(says(&rt, "Undo the last change") && !says(&rt, "Next page") && says(&rt, "1 of 28"));
    assert!(!texts(&rt).iter().any(|t| t.starts_with("No match")), "{:?}", texts(&rt));
    press(&mut rt, "clear");
    write(&mut rt, "thing 3");
    settle(&mut rt);
    assert!(says(&rt, "Thing 3") && !says(&rt, "Atmos shortcuts"));
    // Its key leads to them also while something else is searched for.
    let found = Found::own_shortcuts();
    rt.state.go(&found);
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "Atmos shortcuts") && says(&rt, "Undo the last change"));

    // The way to the rest counts both lists, as the search it leads to does.
    rt.state.search_query = "the".into();
    let found = rt.state.found();
    let all = found.iter().find(|f| f.is_shortcut() && f.name().starts_with("Show all")).expect("no way to the rest");
    assert_eq!(all.key.as_deref(), Some("list keys.shortcuts"));
    let (name, all) = (all.name().to_string(), all.clone());
    rt.state.go(&all);
    rt.invalidate();
    settle(&mut rt);
    let count = name.trim_start_matches("Show all ");
    assert!(texts(&rt).iter().any(|t| *t == format!("{count} of 28")), "{name}: {:?}", texts(&rt));
}

/// "Show all 5" below four of them would stand where the fifth has room.
#[test]
fn the_last_one_is_shown_itself() {
    let service = |name: String| json!({"name": name, "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    for (count, own, all) in [(4, 4, None), (5, 5, None), (6, 4, Some("Show all 6"))] {
        let mut rows: Vec<_> = (0..count).map(|i| service(format!("cloud-{i}.service"))).collect();
        rows.extend((0..12).map(|i| service(format!("other-{i}.service"))));
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::ServicesUser, Reading { rows, ..reading(State::Ok, []) });
        s.search_query = "cloud".into();
        let found = s.found();
        let names: Vec<_> = found.iter().filter(|f| f.is_service()).map(|f| f.name().to_string()).collect();
        assert_eq!(names.iter().filter(|name| name.starts_with("cloud-")).count(), own, "{names:?}");
        assert_eq!(names.iter().find(|name| name.starts_with("Show all")).map(String::as_str), all);
        // It leads to its row, and not to the whole list.
        assert!(all.is_some() || !found.iter().any(Found::is_all));
    }
}

/// Who types keys is led to what they do, and to nothing that is only called alike: "Ctrl + Home" isn't about
/// the page Home. Keys that nothing has are free, for which there is no package.
#[test]
fn keys_lead_to_what_has_them_alone() {
    let row = |does: &str, keys: &str| json!({"id": keys, "does": does, "keys": keys, "also": ""});
    let rows = vec![row("Layout", "Super + L"), row("Keep Alt + Space", "Super + K")];
    let found = |query: &str, read: bool| {
        let mut s = machine(Hub::Windows);
        let state = if read { State::Ok } else { State::Pending };
        s.metrics.put(Metric::KeysShortcuts, Reading { rows: rows.clone(), ..reading(state, []) });
        s.search_query = query.into();
        let names: Vec<_> = s.found().iter().map(|found| found.name().to_string()).collect();
        let rt = app(s, (1040.0, 900.0));
        (names, texts(&rt), rt.find("search-packages").is_some())
    };
    assert_eq!(found("win l", true).0, ["Layout"]);
    for (query, keys) in
        [("ctrl home", "Ctrl + Home"), ("alt space", "Alt + Space"), ("shift+super+f7", "Super + Shift + F7")]
    {
        let (names, said, packages) = found(query, true);
        assert!(names.is_empty() && !packages, "{query}: {names:?}");
        assert!(said.contains(&format!("No desktop shortcut uses {keys}.")), "{query}: {said:?}");
        // Nobody knows before they were read.
        assert!(!found(query, false).1.iter().any(|t| t.starts_with("No desktop shortcut")), "{query}");
    }
    assert!(!found("control sound", true).0.is_empty(), "these are words");
}

/// An app that has the word in its name comes before what is only also called so, but not before what has it in
/// its own name. The rows are below each other in the order that the arrow keys go through.
#[test]
fn an_app_of_that_name_comes_before_a_guess() {
    let mut s = machine(Hub::Home);
    let row =
        |name: &str| json!({"id": name, "name": name, "comment": "", "source": "", "icon": "", "at_login": false});
    let rows = ["Game Vibes", "Docker", "Gamepad Tester"].map(row).to_vec();
    s.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    let service = json!({"name": "game-mode.service", "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: vec![service], ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    for (query, first, last) in [
        ("game", "Game Vibes", "game-mode"),
        ("docker", "Docker without a password", "Docker"),
        ("wallpaper", "Wallpaper", "Appearance"),
    ] {
        press(&mut rt, "search");
        write(&mut rt, query);
        settle(&mut rt);
        let found = rt.state.found();
        let names: Vec<_> = found.iter().map(|f| f.name().to_string()).collect();
        assert_eq!((&*names[0], &**names.last().unwrap()), (first, last), "{query}: {names:?}");
        let tops: Vec<_> = found.iter().map(|f| rect_of(&rt, &format!("/{}", f.row()))[1]).collect();
        assert!(tops.is_sorted(), "{query}: {names:?} {tops:?}");
        rt.state.clear_search();
        rt.invalidate();
        settle(&mut rt);
    }
}

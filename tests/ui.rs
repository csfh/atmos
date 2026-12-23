//! Drives the window headlessly: pages, navigation, search, and that controls ask atmosd for the
//! right thing.

use atmos::metrics::{History, Metric, Reading, State, Value, Work};
use atmos::state::{Dialog, Landing, Lever, Overlay, Ringed, Span, Step, Target, Toast};
use atmos::{AppState, Hub, view};
use rune::{Env, Key, KeyEvent, Mods, PointerButton, Runtime};
use serde_json::{Value as Json, json};

fn app(state: AppState, size: (f32, f32)) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(rt);
}

fn key(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
}

fn write(rt: &mut Runtime<AppState>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.into()));
    }
    settle(rt);
}

/// The backend's own made-up machine, with every reading atmosd would send for it.
fn machine(hub: Hub) -> AppState {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let all: serde_json::Map<String, Json> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut s = AppState { active_hub: hub, ..AppState::default() };
    for (name, mut reading) in all {
        reading["state"] = json!(if reading.get("reason").is_some() { "unavailable" } else { "ok" });
        reading["at"] = json!(1);
        s.metrics.put(Metric::from_name(&name).unwrap(), serde_json::from_value(reading).unwrap());
    }
    text_size(&mut s, 12.0);
    s
}

/// Everything is drawn larger with a text size above 12.
fn text_size(s: &mut AppState, size: f64) {
    s.metrics.put(Metric::AppearanceTextSize, reading(State::Ok, [(String::new(), size)]));
}

fn reading(state: State, values: impl IntoIterator<Item = (String, f64)>) -> Reading {
    let reason = (state != State::Ok).then(|| "it broke".to_string());
    let values = values.into_iter().map(|(key, v)| (key, Value::Number(v))).collect();
    Reading { state, reason, at: 1, values, ..Reading::default() }
}

fn single(state: State, value: Value) -> Reading {
    Reading { values: [(String::new(), value)].into(), ..reading(state, []) }
}

/// What the last press asked atmosd for, without the request's number.
fn asked(rt: &mut Runtime<AppState>) -> Json {
    let mut last = rt.state.metrics.unsent.pop().expect("nothing was asked for");
    assert!(rt.state.metrics.unsent.is_empty(), "more was asked for");
    last.as_object_mut().unwrap().remove("id");
    last
}

/// A text without what only decides how it is drawn.
fn plain(text: &str) -> String {
    text.replace('\u{a0}', " ").replace(['\u{202f}', '\u{2060}'], "")
}

fn texts(rt: &Runtime<AppState>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).map(|text| plain(&text)).collect()
}

fn role(rt: &Runtime<AppState>, key: &str) -> String {
    rt.elements().iter().find(|e| e.path.ends_with(key)).unwrap_or_else(|| panic!("no {key}")).role.to_string()
}

#[test]
fn every_page_fits_its_window() {
    for &hub in Hub::ALL {
        for width in [560.0, 760.0, 1040.0, 1600.0] {
            for known in [true, false] {
                let state = if known { machine(hub) } else { AppState { active_hub: hub, ..AppState::default() } };
                let rt = app(state, (width, 720.0));
                for e in rt.elements() {
                    let [x, _, w, _] = e.rect;
                    let end = x + w;
                    assert!(x >= -0.5 && end <= width + 0.5, "{hub:?} at {width}: {} spans {x}..{end}", e.path);
                }
            }
        }
    }
}

/// Names come from devices, programs and files, and can be anything. Nothing may leave its card,
/// lie over what is beside it, or lose its name.
#[test]
fn rows_hold_whatever_things_are_called() {
    let long = "averyveryverylongnamewithoutanyspaces".repeat(5);
    let names =
        [&long, "", "静かな部屋のワイヤレスイヤホン", "سماعة الرأس", "🎧👨‍👩‍👧 Pat's 🎉", "x", &"many words ".repeat(20)];
    let free =
        ["name", "about", "comment", "command", "value", "version", "reason", "state", "user", "device", "title"];
    for &hub in Hub::ALL {
        for width in [560.0, 1040.0] {
            let mut s = machine(hub);
            for metric in atmos::pages::metrics(hub) {
                let mut now = s.metrics.get(metric).clone();
                let named = matches!(now.values.get(""), Some(Value::Text(_))) && !metric.writable();
                // A size is written by atmosd, whatever the machine.
                if named && metric != Metric::MemoryTotal {
                    now.values.insert(String::new(), Value::Text(long.clone()));
                }
                // The columns are what the page reads by name, so what isn't free stays.
                let mut rows = serde_json::to_value(&now.rows).unwrap();
                for (i, row) in rows.as_array_mut().into_iter().flatten().enumerate() {
                    for (column, cell) in row.as_object_mut().unwrap() {
                        let kind = metric == Metric::DiagnosticsProblems && column == "name";
                        if cell.is_string() && free.contains(&column.as_str()) && !kind {
                            *cell = json!(names[i % names.len()]);
                        }
                    }
                }
                now.rows = serde_json::from_value(rows).unwrap();
                s.metrics.put(metric, now);
            }
            let rt = app(s, (width, 6000.0));
            let all = rt.elements();
            let page = all.iter().find(|e| e.path.ends_with("/page")).unwrap().rect;
            for e in all.iter().filter(|e| e.path.contains("/page/")) {
                let end = e.rect[0] + e.rect[2];
                assert!(end <= page[0] + page[2] + 0.5, "{hub:?} at {width}: {} ends at {end}", e.path);
                // What a row is about, and what is beside it.
                let Some(row) = e.path.strip_suffix("/labels") else { continue };
                assert!(e.rect[2] >= 100.0, "{hub:?} at {width}: {} has {}", e.path, e.rect[2]);
                for beside in ["/control", "/value-box"] {
                    let beside = format!("{row}{beside}");
                    let Some(other) = all.iter().find(|e| e.path == beside) else { continue };
                    assert!(other.rect[0] >= end, "{hub:?} at {width}: {beside} lies over the name");
                }
            }
            for name in all.iter().filter(|e| e.path.ends_with(" label")) {
                assert!(name.text.as_deref().is_none_or(|t| !t.trim().is_empty()), "{hub:?}: {} is blank", name.path);
            }
        }
    }
}

/// The quiet buttons of a list have room around their words that isn't seen. The words line up with
/// the values and buttons of the other rows.
#[test]
fn the_buttons_of_a_list_line_up() {
    let rt = app(machine(Hub::Network), (1040.0, 2000.0));
    let all = rt.elements();
    let end = |tail: &str| {
        let e = all.iter().find(|e| e.path.ends_with(tail)).unwrap_or_else(|| panic!("no {tail}"));
        e.rect[0] + e.rect[2]
    };
    let edge = end("/network.address value");
    let joins: Vec<_> = all
        .iter()
        .filter(|e| e.path.contains("list network.wifi_networks") && e.text.as_deref() == Some("Join"))
        .map(|e| e.rect[0] + e.rect[2])
        .collect();
    assert!(!joins.is_empty() && joins.iter().all(|x| (x - edge).abs() < 1.0), "{joins:?}, the values at {edge}");
}

/// Without atmosd no page can be relied on, so each says so, once it is more than a restart.
#[test]
fn a_lost_atmosd_is_told_on_every_page() {
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        rt.poll = Some(atmos::live::poll);
        let told = |rt: &Runtime<AppState>| {
            rt.elements().iter().any(|e| e.path.ends_with("/gone/labels") && e.role == "alert")
        };
        let wait = |rt: &mut Runtime<AppState>, frames: usize| (0..frames).for_each(|_| _ = rt.frame(1.0 / 60.0));
        rt.state.metrics.lose(Some("atmosd stopped"));
        rt.invalidate();
        wait(&mut rt, 60);
        rt.state.metrics.lose(None);
        wait(&mut rt, 180);
        assert!(!told(&rt), "a restart is told");

        rt.state.metrics.lose(Some("run `just build` and see"));
        rt.invalidate();
        wait(&mut rt, 60);
        assert!(!told(&rt), "told too soon");
        wait(&mut rt, 120);
        assert!(told(&rt));
        assert!(texts(&rt).iter().any(|t| t.contains("is gone: run just build and see. Until")));
        press(&mut rt, "nav-home");
        assert!(told(&rt), "only on one page");
        let all = rt.elements();
        let rect = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap().rect;
        let ([x, y, w, h], button, title) = (rect("/gone"), rect("/try-again"), rect("/page-header"));
        assert!(button[0] >= x && button[0] + button[2] <= x + w && x + w <= width);
        assert!(y + h <= title[1], "it lies over the page");

        press(&mut rt, "try-again");
        assert!(rt.state.metrics.retrying() && texts(&rt).contains(&"Trying…".into()));
        // The next failure ends the try, and the button is there for another.
        rt.state.metrics.lose(Some("atmosd did not answer"));
        rt.invalidate();
        settle(&mut rt);
        assert!(told(&rt) && texts(&rt).contains(&"Try again".into()));
        rt.state.metrics.lose(None);
        rt.invalidate();
        settle(&mut rt);
        assert!(!told(&rt));
    }
}

/// The bar at the top says that values are live only once there are any, and why they aren't is
/// told in one place.
#[test]
fn the_status_is_true() {
    let status = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/live/status")).and_then(|e| e.text).unwrap()
    };
    let mut rt = app(AppState::default(), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    assert_eq!(status(&rt), "Connecting…");
    rt.state.metrics = machine(Hub::Home).metrics;
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(status(&rt), "Live");
    rt.state.metrics.lose(Some("atmosd did not answer"));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(status(&rt), "Connecting…");
    settle(&mut rt);
    assert_eq!(status(&rt), "Not connected");
    assert_eq!(texts(&rt).iter().filter(|t| t.contains("atmosd did not answer")).count(), 1);
    rt.state.metrics.lose(None);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(status(&rt), "Live");
}

/// What can be done with the service is in the menu of the word that says how it is doing.
#[test]
fn the_service_has_a_menu() {
    let status = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/live/status")).and_then(|e| e.text).unwrap()
    };
    let is_open = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.key.as_deref() == Some("service-menu"));
    for size in [(1040.0, 720.0), (560.0, 420.0)] {
        let mut rt = app(machine(Hub::Home), size);
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, "live");
        let [x, y, w, h] = rect_of(&rt, "/service-menu");
        assert!(x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1, "{size:?}: {x} {y} {w} {h}");

        // The switch stays open to show what it did.
        let on = rt.state.metrics.flag(Metric::HistoryCollecting).unwrap();
        press(&mut rt, "service-collect");
        assert_eq!(asked(&mut rt), json!({"op": "metrics.collect", "value": !on}));
        assert!(is_open(&rt));
        // Nothing is cut short.
        press(&mut rt, "service-restart");
        assert!(rt.state.metrics.unsent.is_empty() && is_open(&rt));
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "service-restart");
        assert_eq!(asked(&mut rt)["op"], "daemon.stop");
        assert!(!is_open(&rt));
        rt.state.metrics.lose(Some("atmosd stopped"));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(status(&rt), "Restarting…");
    }

    // From the keyboard, and Escape closes it.
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "live");
    (0..3).for_each(|_| key(&mut rt, Key::Down));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "log"}));
    press(&mut rt, "live");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!is_open(&rt));

    // When it is gone it can be started, and its log says why. It is told as it is written, in full.
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.state.metrics.lose(Some("atmosd stopped"));
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "live");
    assert!(texts(&rt).iter().any(|t| t == "atmosd stopped. Until it is back, changes fail."), "{:?}", texts(&rt));
    press(&mut rt, "service-collect");
    assert!(rt.state.metrics.unsent.is_empty());
    press(&mut rt, "service-log");
    assert_eq!(asked(&mut rt), json!({"op": "log"}));
    press(&mut rt, "live");
    press(&mut rt, "service-start");
    assert!(rt.state.metrics.retrying() && !is_open(&rt));
}

/// The dot beats while there is something to be live about and somebody to see it.
#[test]
fn the_dot_beats_now_and_then() {
    let beats = |rt: &mut Runtime<AppState>| {
        let had = rt.state.beats;
        (0..10).for_each(|_| settle(rt));
        rt.state.beats - had
    };
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let dot = rect_of(&rt, "/live/dot");
    assert!((2..=3).contains(&beats(&mut rt)));
    assert_eq!(rect_of(&rt, "/live/dot"), dot);
    rt.state.metrics.put(Metric::AccessibilityReduceMotion, single(State::Ok, Value::Flag(true)));
    assert_eq!(beats(&mut rt), 0);
    rt.state.metrics.put(Metric::AccessibilityReduceMotion, single(State::Ok, Value::Flag(false)));
    assert!(beats(&mut rt) > 0);
    rt.state.away = true;
    assert_eq!(beats(&mut rt), 0);
}

/// Commands and paths are set apart, and nobody sees how.
#[test]
fn code_in_a_note_is_set_apart() {
    for (hub, want) in [(Hub::Agentic, "which atmos mcp starts."), (Hub::Hooks, "in ~/.config/omarchy/hooks.")] {
        let rt = app(machine(hub), (1040.0, 900.0));
        assert!(texts(&rt).iter().any(|t| t.contains(want)), "{hub:?}");
    }
    // Neither is broken in two, and its fill has room beside the words around it.
    for (hub, want) in [
        (Hub::Agentic, "\u{202f}atmos\u{a0}mcp\u{202f}"),
        (Hub::Hooks, "\u{202f}~/\u{2060}.config/\u{2060}omarchy/\u{2060}hooks\u{202f}."),
    ] {
        let rt = app(machine(hub), (560.0, 900.0));
        assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|t| t.contains(want))), "{hub:?}");
        // Whoever has it read out gets the words alone.
        let told = rt.accessibility_json().to_string();
        assert!(told.contains(&plain(want).trim_end_matches(['.', ' ']).to_string()), "{hub:?}: {told}");
        assert!(!told.contains(['\u{202f}', '\u{2060}']), "{hub:?}");
    }
    for &hub in Hub::ALL {
        let rt = app(machine(hub), (1040.0, 900.0));
        assert!(!texts(&rt).iter().any(|t| t.contains('`')), "{hub:?} shows a backtick");
    }
}

/// A command in what went wrong is set apart too, wherever that is told. In a row it can be copied, so
/// nothing is put in between.
#[test]
fn code_in_a_failure_is_set_apart() {
    const WHY: &str = "this is what does it. Use `atmos service stop` in a terminal";
    let told = "This is what does it. Use atmos service stop in a terminal";
    let shown = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().into_iter().find(|e| e.path.contains(key) && e.text.as_deref().is_some_and(|t| plain(t) == told))
    };
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    rt.state.metrics.set(Metric::BarVisible, Value::Flag(false));
    rt.state.metrics.answer(1_000_001, Err(WHY.into()));
    rt.state.know();
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(shown(&rt, "bar.visible").and_then(|e| e.text).as_deref(), Some(told));
    let read_out = rt.accessibility_json().to_string();
    assert!(read_out.contains(told) && !read_out.contains('`'), "{read_out}");

    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    rt.state.toasts =
        vec![Toast { key: "services.stop".into(), hub: Hub::Services, text: WHY.into(), failed: true, until: None }];
    rt.invalidate();
    settle(&mut rt);
    assert!(shown(&rt, "/toasts").is_some(), "{:?}", texts(&rt));
    assert!(!rt.accessibility_json().to_string().contains('`'));
}

/// Before anything was read no page may show a value.
#[test]
fn nothing_is_made_up() {
    for &hub in Hub::ALL {
        let rt = app(AppState { active_hub: hub, ..AppState::default() }, (1040.0, 3000.0));
        for e in rt.elements() {
            assert!(!["switch", "slider", "combobox"].contains(&e.role), "{hub:?} has a control: {}", e.path);
        }
        assert!(!texts(&rt).iter().any(|t| t.contains("GB") || t.ends_with('%')), "{hub:?}: {:?}", texts(&rt));
    }
}

#[test]
fn every_page_opens_from_the_sidebar() {
    let mut rt = app(AppState::default(), (1040.0, 2000.0));
    for &hub in Hub::ALL {
        press(&mut rt, &format!("nav-{}", hub.slug()));
        assert_eq!(rt.state.active_hub, hub);
    }
}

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
    assert!(texts(&rt).contains(&"Bluetooth / Adapter".into()));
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

#[test]
fn a_switch_asks_and_tells_how_it_went() {
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    let was = rt.state.metrics.flag(Metric::WindowsBlur).unwrap();
    press(&mut rt, "windows.blur");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "windows.blur", "value": !was}));
    // It shows the new value at once, and says that it is waiting.
    assert_eq!(rt.state.metrics.flag(Metric::WindowsBlur), Some(!was));
    assert!(texts(&rt).contains(&"Working…".into()));

    rt.state.metrics.answer(1_000_001, Err("Hyprland refused it".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.metrics.flag(Metric::WindowsBlur), Some(was));
    assert!(texts(&rt).contains(&"Hyprland refused it".into()));
    press(&mut rt, "nav-home");
    assert_eq!(rt.state.metrics.work("windows.blur"), None);
}

#[test]
fn a_slider_sets_once_on_release_and_escape_puts_it_back() {
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    let was = rt.state.metrics.number(Metric::WindowsGapsIn).unwrap();
    let (x, y) = rt.find("windows.gaps_in-slider").unwrap();
    let drag = |rt: &mut Runtime<AppState>| {
        rt.pointer_down(x, y);
        rt.pointer_move(x + 40.0, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.drag.as_ref().unwrap().1 > was && rt.state.metrics.unsent.is_empty());
    };
    drag(&mut rt);
    key(&mut rt, Key::Escape);
    rt.pointer_up(x + 40.0, y);
    settle(&mut rt);
    assert!(rt.state.drag.is_none() && rt.state.metrics.unsent.is_empty());

    drag(&mut rt);
    rt.pointer_up(x + 40.0, y);
    settle(&mut rt);
    let set = asked(&mut rt);
    assert_eq!((&set["op"], &set["key"]), (&json!("metrics.set"), &json!("windows.gaps_in")));
    assert!(set["value"].as_f64().unwrap() > was);
}

/// What goes below and above zero is filled from there, and what doesn't from the start.
#[test]
fn a_slider_is_filled_from_zero() {
    let parts = |metric: Metric, hub: Hub, value: f64| {
        let mut s = machine(hub);
        s.metrics.put(metric, reading(State::Ok, [(String::new(), value)]));
        let rt = app(s, (1040.0, 1600.0));
        let slider = format!("/{}-slider/", metric.name());
        let part = move |rt: &Runtime<AppState>, name: &str| {
            let end = format!("{slider}{name}");
            rt.elements().iter().find(|e| e.path.ends_with(&end)).map(|e| (e.rect[0], e.rect[0] + e.rect[2]))
        };
        let middle = |(from, to): (f32, f32)| (from + to) / 2.0;
        (
            part(&rt, "fill").unwrap(),
            part(&rt, "track").unwrap(),
            part(&rt, "zero").map(middle),
            part(&rt, "knob").map(middle).unwrap(),
        )
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.6;
    for value in [-0.5, 0.0, 0.5] {
        let (fill, track, zero, knob) = parts(Metric::InputSensitivity, Hub::Input, value);
        let zero = zero.expect("zero isn't marked");
        assert!(near(zero, (track.0 + track.1) / 2.0));
        assert!(near(fill.0, zero.min(knob)) && near(fill.1, zero.max(knob)), "{value}: {fill:?} {zero} {knob}");
    }
    let (fill, track, zero, knob) = parts(Metric::WindowsGapsIn, Hub::Windows, 5.0);
    assert!(zero.is_none() && near(fill.0, track.0) && near(fill.1, knob));
}

/// A slider follows each key, but a key that is held down sets it once more at the end, not with
/// every repeat.
#[test]
fn keys_move_a_slider_and_set_it_once_they_rest() {
    let metric = Metric::WindowsGapsIn;
    let (min, max, step) = metric.range().unwrap();
    let open = || {
        let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.put(metric, reading(State::Ok, [(String::new(), min + 2.0 * step)]));
        rt.invalidate();
        for _ in 0..90 {
            if !rt.elements().iter().any(|e| e.focused && e.path.ends_with("windows.gaps_in-slider")) {
                key(&mut rt, Key::Tab);
            }
        }
        rt.state.metrics.unsent.clear();
        rt
    };
    let sent = |rt: &mut Runtime<AppState>| -> Vec<f64> {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        all.iter().filter(|a| a["key"] == metric.name()).map(|a| a["value"].as_f64().unwrap()).collect()
    };
    let rest = |rt: &mut Runtime<AppState>| (0..30).for_each(|_| _ = rt.frame(1.0 / 60.0));

    let mut rt = open();
    key(&mut rt, Key::Right);
    assert_eq!(sent(&mut rt), [min + 3.0 * step], "the first step waits");
    rest(&mut rt);
    assert!(sent(&mut rt).is_empty(), "one step is set twice");

    for i in 0..5 {
        key(&mut rt, Key::Right);
        assert_eq!(rt.state.moved(&metric.into()), Some(min + (4 + i) as f64 * step));
        rt.frame(1.0 / 30.0);
    }
    assert_eq!(sent(&mut rt), [min + 4.0 * step]);
    rest(&mut rt);
    assert_eq!(sent(&mut rt), [min + 8.0 * step]);
    assert_eq!((rt.state.nudged.clone(), rt.state.metrics.number(metric)), (None, Some(min + 8.0 * step)));

    key(&mut rt, Key::End);
    key(&mut rt, Key::Home);
    rest(&mut rt);
    assert_eq!(sent(&mut rt), [max, min]);
    key(&mut rt, Key::Home);
    assert!(sent(&mut rt).is_empty(), "it is there already");

    // Leaving the page sets it at once, rather than never.
    let mut rt = open();
    (0..3).for_each(|_| key(&mut rt, Key::Right));
    press(&mut rt, "nav-home");
    assert_eq!(sent(&mut rt), [min + 3.0 * step, min + 5.0 * step]);
}

#[test]
fn a_menu_opens_is_searched_and_chooses() {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    zones.values = [(String::new(), Value::Text("Zone/3".into()))].into();
    s.metrics.put(Metric::SystemTimezone, zones);
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    assert!(matches!(&rt.state.overlay, Some(Overlay::Menu(key)) if key == "system.timezone"));
    write(&mut rt, "zone 27");
    assert!(rt.find("option-Zone∕3").is_none());
    press(&mut rt, "option-Zone∕27");
    assert!(rt.state.overlay.is_none());
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "system.timezone", "value": "Zone/27"}));

    press(&mut rt, "system.timezone-trigger");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());
}

#[test]
fn a_dialog_asks_for_what_is_missing() {
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).contains(&what.into());
    let mut rt = app(machine(Hub::Profiles), (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "profiles.save button");
    assert!(matches!(rt.state.overlay, Some(Overlay::Dialog(_))));
    assert!(!says(&rt, "Enter a name"), "it complains before anything was done");
    press(&mut rt, "dialog-accept");
    assert!(rt.state.overlay.is_some() && rt.state.metrics.unsent.is_empty(), "it went on without a name");
    assert!(says(&rt, "Enter a name"));
    // The field has the keyboard, and typing takes the message away.
    write(&mut rt, "Evening!");
    assert!(!says(&rt, "Enter a name"));
    key(&mut rt, Key::Enter);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.save", "value": {"name": "Evening!"}}));
    assert!(rt.state.overlay.is_some() && says(&rt, "Working…"));

    // What atmosd refuses can be put right.
    let reason = "a name is up to 40 letters, digits, spaces and dashes";
    rt.state.metrics.answer(1_000_001, Err(reason.into()));
    rt.invalidate();
    settle(&mut rt);
    let shown = "A name is up to 40 letters, digits, spaces and dashes";
    assert!(says(&rt, shown) && !says(&rt, "Working…"));
    assert_eq!(rt.state.typed("dialog-name"), "Evening!");
    key(&mut rt, Key::Backspace);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.save", "value": {"name": "Evening"}}));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.typed("dialog-name").is_empty());

    // Without waiting for it, too.
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Dusk");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    press(&mut rt, "dialog-cancel");
    assert!(rt.state.overlay.is_none() && rt.state.typed("dialog-name").is_empty());
    rt.state.metrics.answer(1_000_003, Err("the disk is full".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.toasts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["the disk is full"]);

    // One that is there already has a row, which tells it.
    rt.state.toasts.clear();
    rt.state.metrics.unsent.clear();
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Night");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    press(&mut rt, "dialog-cancel");
    rt.state.metrics.answer(1_000_004, Err("the disk is full".into()));
    rt.invalidate();
    settle(&mut rt);
    let row = rect_of(&rt, "/list profiles.saved Night");
    let told = rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("The disk is full")).map(|e| e.rect);
    let told: Vec<_> = told.collect();
    assert!(told.len() == 1 && told[0][1] >= row[1] && told[0][1] < row[1] + row[3], "{told:?} in {row:?}");
    assert!(rt.state.toasts.is_empty());
}

#[test]
fn themes_and_accents_are_chosen_by_their_picture() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    press(&mut rt, "theme-catppuccin-latte");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.theme", "value": "catppuccin-latte"}));
    press(&mut rt, "accent-green");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.accent", "value": "green"}));
}

/// The card that was picked stays under the pointer, says how it is going, and grows no taller.
#[test]
fn a_theme_card_tells_how_picking_it_went() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    let place = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).unwrap().rect;
    let cards = |rt: &Runtime<AppState>| (place(rt, "/theme-tokyo-night"), place(rt, "/theme-catppuccin-latte"));
    let still = |rt: &Runtime<AppState>, was: ([f32; 4], [f32; 4]), when: &str| {
        let now = cards(rt);
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.6);
        assert!(near(was.0, now.0) && near(was.1, now.1), "{when}: {was:?} to {now:?}");
    };
    let before = cards(&rt);

    press(&mut rt, "theme-catppuccin-latte");
    assert!(rt.elements().iter().any(|e| e.path.ends_with("theme-catppuccin-latte/caption/busy")));
    still(&rt, before, "being applied");

    let reason = "omarchy-theme-set: the theme could not be read, because its folder is gone";
    rt.state.metrics.answer(1_000_001, Err(reason.into()));
    rt.invalidate();
    settle(&mut rt);
    let told: Vec<_> =
        rt.elements().into_iter().filter(|e| e.text.as_deref().is_some_and(|t| plain(t) == reason)).collect();
    assert_eq!(told.len(), 1);
    assert!(told[0].path.contains("theme-catppuccin-latte/"));
    still(&rt, before, "refused");

    // Once it is applied, the next visit has it first.
    press(&mut rt, "theme-catppuccin-latte");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(!texts(&rt).contains(&reason.into()));
    still(&rt, before, "applied");
    press(&mut rt, "nav-home");
    press(&mut rt, "nav-appearance");
    let (dark, latte) = cards(&rt);
    assert!(latte[0] < dark[0]);
}

/// Tab comes to what is chosen, not to what is first. Arrows look through the themes without
/// applying any.
#[test]
fn choices_are_entered_at_the_chosen_one() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1600.0));
    let focused =
        |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
    press(&mut rt, "accent-green");
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    asked(&mut rt);
    press(&mut rt, "nav-appearance");
    let mut stops = Vec::new();
    for _ in 0..80 {
        key(&mut rt, Key::Tab);
        let at = focused(&rt);
        stops.push(at.rsplit('/').next().unwrap_or_default().to_string());
        if at.ends_with("/theme-tokyo-night") {
            key(&mut rt, Key::Right);
            assert!(focused(&rt).ends_with("/theme-catppuccin-latte"));
            assert!(rt.state.metrics.unsent.iter().all(|sent| sent["key"] != "appearance.theme"), "it was applied");
            key(&mut rt, Key::Left);
        }
    }
    let at = |start: &str| {
        let mut all: Vec<_> = stops.iter().filter(|stop| stop.starts_with(start)).cloned().collect();
        all.dedup();
        all
    };
    assert_eq!(at("theme-"), ["theme-tokyo-night"], "{stops:?}");
    assert_eq!(at("accent-"), ["accent-green"], "{stops:?}");
}

#[test]
fn home_flips_its_tiles() {
    let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
    let was = rt.state.metrics.flag(Metric::AudioMuted).unwrap();
    press(&mut rt, "quick audio.muted");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "audio.muted", "value": !was}));
}

/// A change on trial can be kept or taken back from any page.
#[test]
fn a_trial_asks_whether_to_keep_it() {
    let mut s = machine(Hub::Home);
    let until =
        (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() + 9_500) as f64;
    let rows = vec![json!({"name": "input.layout", "until": until})];
    s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    assert!(texts(&rt).iter().any(|t| t == "It is taken back in 10 seconds." || t == "It is taken back in 9 seconds."));
    press(&mut rt, "trial-keep");
    assert_eq!(asked(&mut rt), json!({"op": "trials.keep", "key": "input.layout"}));
}

/// Whoever swaps the buttons of the mouse is asked, in words of its own, and gets the keyboard back
/// to the switch.
#[test]
fn swapped_mouse_buttons_are_on_trial() {
    let on = |rt: &Runtime<AppState>| {
        rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default()
    };
    let mut s = machine(Hub::Input);
    on_trial(&mut s);
    let mut trials = s.metrics.get(Metric::AtmosTrials).clone();
    trials.rows[0]["name"] = json!("input.left_handed");
    s.metrics.put(Metric::AtmosTrials, trials);
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    assert!(rt.find("input.left_handed").is_some());
    assert!(texts(&rt).iter().any(|t| t == "Keep the mouse buttons like this?"), "{:?}", texts(&rt));
    while on(&rt) != "trial-undo" {
        key(&mut rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
    }
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), json!({"op": "trials.undo", "key": "input.left_handed"}));
    rt.state.metrics.put(Metric::AtmosTrials, reading(State::Ok, []));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(on(&rt), "input.left_handed");
}

/// A screen reader is told of a trial once, not with every second, and of an answer to it. Once
/// one is chosen the buttons wait, and what became of it isn't told of the next trial.
#[test]
fn a_trial_is_told_once_and_answered_once() {
    let end = |s: &mut AppState| {
        s.metrics.put(Metric::AtmosTrials, Reading { rows: Vec::new(), ..reading(State::Ok, []) });
        s.metrics.forget_trials(&[]);
    };
    let ends_in = |s: &mut AppState, ms: u128| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let rows = vec![json!({"name": "input.layout", "until": (now + ms) as f64})];
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
    };
    let mut s = machine(Hub::Home);
    ends_in(&mut s, 19_500);
    let mut rt = app(s, (1040.0, 900.0));
    let told = announced(&rt);
    assert_eq!(told, ["Keep the new keyboard layout? It is taken back by itself unless you keep it."]);
    ends_in(&mut rt.state, 500);
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).contains(&"It is taken back in 1 second.".into()));
    assert_eq!(announced(&rt), told);

    press(&mut rt, "trial-keep");
    assert_eq!(asked(&mut rt)["op"], "trials.keep");
    assert_eq!(rt.state.metrics.work("trial input.layout"), Some(&Work::Busy));
    press(&mut rt, "trial-keep");
    press(&mut rt, "trial-undo");
    assert!(rt.state.metrics.unsent.is_empty(), "it is asked twice");

    rt.state.metrics.fail("trial input.layout", "no such trial".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), [format!("No such trial. {}", told[0])]);
    end(&mut rt.state);
    ends_in(&mut rt.state, 19_500);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), told, "an old answer is told of a new trial");
}

#[test]
fn readings_say_what_is_wrong_with_them() {
    let shown = |reading: Reading| {
        let mut s = AppState { active_hub: Hub::Sound, ..AppState::default() };
        s.metrics.put(Metric::AudioVolume, reading);
        texts(&app(s, (1040.0, 900.0)))
    };
    let number = |state| single(state, Value::Number(40.0));
    assert!(shown(number(State::Ok)).contains(&"40%".into()));
    let stale = shown(number(State::Stale));
    assert!(stale.contains(&"40%".into()) && stale.contains(&"Not updating: it broke".into()), "{stale:?}");
    assert!(shown(reading(State::Unavailable, [])).contains(&"It broke".into()));
    assert!(shown(reading(State::Denied, [])).contains(&"Atmos may not read this: it broke".into()));
}

/// Settings missing for one reason are one line.
#[test]
fn missing_settings_are_told_once() {
    let mut s = AppState { active_hub: Hub::Power, ..AppState::default() };
    for metric in [Metric::BatteryCharge, Metric::BatteryState, Metric::BatteryTimeLeft] {
        s.metrics.put(metric, Reading { reason: Some("no battery".into()), ..reading(State::Unavailable, []) });
    }
    let rt = app(s, (1040.0, 900.0));
    let told: Vec<_> = texts(&rt).into_iter().filter(|t| t.to_lowercase().contains("no battery")).collect();
    assert_eq!(told.len(), 1, "{told:?}");

    // The title of a section says what all of it is about.
    let mut s = machine(Hub::Tweaks);
    let gone = || Reading { reason: Some("a-tool is not installed".into()), ..reading(State::Unavailable, []) };
    let memory = &atmos::pages::of(Hub::Tweaks)[0];
    memory.items.iter().flat_map(|item| item.metrics()).for_each(|metric| s.metrics.put(*metric, gone()));
    assert!(texts(&app(s, (1040.0, 900.0))).contains(&"Not available: a-tool is not installed.".into()));
}

#[test]
fn threads_are_drawn_in_number_order() {
    let mut s = AppState { active_hub: Hub::Monitor, ..AppState::default() };
    s.metrics.put(Metric::CpuThreadUsage, reading(State::Ok, (0..32).map(|i| (i.to_string(), f64::from(i)))));
    let rt = app(s, (1040.0, 900.0));
    let mut bars: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|e| Some((e.path.rsplit('/').next()?.strip_prefix("thread-")?.parse::<u32>().ok()?, e.rect[0])))
        .collect();
    bars.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(bars.iter().map(|b| b.0).collect::<Vec<_>>(), (0..32).collect::<Vec<_>>());
}

#[test]
fn charts_say_what_they_show() {
    let caption = |history: Option<Result<History, String>>| {
        let mut s = machine(Hub::Monitor);
        if let Some(history) = history {
            s.metrics.put_history(Metric::CpuUsage, history);
        }
        texts(&app(s, (1040.0, 6000.0)))
    };
    assert!(!caption(None).iter().any(|t| t == "Reading" || t == "100%"));
    assert!(caption(Some(Err("no disk".into()))).contains(&"No disk".into()));
    // With a gap, and a reading at each end.
    let points = [0, 1, 2, 50, 287].map(|i| [f64::from(i) * 300_000.0, 20.0, 10.0, 60.0]);
    let history =
        History { from: 0, to: 86_400_000, step_ms: 300_000, points: [(String::new(), points.to_vec())].into() };
    assert!(
        ["100%", "50%", "0", "24 hours ago", "12 hours ago", "Now"]
            .iter()
            .all(|t| caption(Some(Ok(history.clone()))).contains(&t.to_string()))
    );

    // Pointing at a chart tells the value and the time there, beside the pointer. What is said
    // of now stays.
    let mut s = machine(Hub::Monitor);
    s.metrics.put_history(Metric::CpuUsage, Ok(history));
    let mut rt = app(s, (1040.0, 6000.0));
    let find = |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end));
    let [x, y, w, h] = find(&rt, "chart cpu.usage").unwrap().rect;
    let now = find(&rt, "chart cpu.usage card/head/value").unwrap().text;
    assert_eq!(now.as_deref(), Some("25%"));
    rt.pointer_move(x + 1.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(find(&rt, "chart-tip/at-0/value").unwrap().text.as_deref(), Some("20%"));
    assert_eq!(find(&rt, "chart cpu.usage card/head/value").unwrap().text, now);
    assert!(texts(&rt).contains(&"100%".into()));
    let tip = find(&rt, "chart-tip").unwrap().rect;
    assert!(tip[0] > x && tip[0] < x + 40.0, "{tip:?} is not beside the pointer");
    // At the other end it goes to the other side, and in a gap nothing is made up.
    rt.pointer_move(x + w - 1.0, y + h / 2.0);
    settle(&mut rt);
    let tip = find(&rt, "chart-tip").unwrap().rect;
    assert!(tip[0] + tip[2] <= 1040.0, "{tip:?} is cut off");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert_eq!(find(&rt, "chart-tip/at-0/value").unwrap().text.as_deref(), Some("—"));
    assert!(find(&rt, "chart cpu.usage/dot-0").is_none());
    rt.pointer_move(x + w / 2.0, y - 100.0);
    settle(&mut rt);
    assert!(rt.state.hovered.is_none());

    press(&mut rt, "span-Hour");
    assert_eq!(rt.state.span, Span::Hour);
}

#[test]
fn collecting_has_its_own_request() {
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::HistoryCollecting, single(State::Ok, Value::Flag(true)));
    let mut rt = app(s, (1040.0, 6000.0));
    assert_eq!(role(&rt, "history.collecting"), "switch");
    press(&mut rt, "history.collecting");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.collect", "value": false}));
    assert_eq!(rt.state.metrics.work("history.collecting"), Some(&Work::Busy));
}

#[test]
fn favorites_are_pinned_with_the_star() {
    let mut rt = app(AppState { active_hub: Hub::Sound, ..AppState::default() }, (1040.0, 900.0));
    press(&mut rt, "favorite");
    press(&mut rt, "nav-favorites");
    press(&mut rt, "open-sound");
    assert_eq!(rt.state.active_hub, Hub::Sound);
}

#[test]
fn slugs_lead_to_pages() {
    assert_eq!(Hub::from_slug("home"), Some(Hub::Home));
    assert_eq!(Hub::from_slug("network/wifi"), Some(Hub::Network));
    assert_eq!(Hub::from_slug("unknown-hub"), None);
}

/// Every control has the theme's focus ring. One that was forgotten falls back to Rune's own, in
/// a blue that belongs to no theme.
#[test]
fn the_focus_ring_is_the_themes() {
    let stray = rune::SystemAccent::DEFAULT.focus(true).premul(1.0);
    for hub in [Hub::Home, Hub::Sound, Hub::Appearance, Hub::Windows, Hub::Workspaces, Hub::Services] {
        let mut rt = app(machine(hub), (1040.0, 720.0));
        rt.set_tab_visits_controls(true);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..400 {
            key(&mut rt, Key::Tab);
            let focused = rt.elements().into_iter().find(|e| e.focused).map(|e| e.path).unwrap_or_default();
            assert!(rt.instances.iter().all(|i| i.border != stray), "{hub:?}: {focused}");
            if !seen.insert(focused) {
                break; // once around
            }
        }
        // The search, the open page, the star, and what is on the page.
        assert!(seen.len() >= 6, "{hub:?}: Tab reached only {seen:?}");
    }
}

fn placeholders(rt: &Runtime<AppState>) -> usize {
    rt.elements().iter().filter(|e| e.label.as_deref() == Some("Reading")).count()
}

/// What is being read has a placeholder of its own size, so the page stays put as values come in.
#[test]
fn nothing_moves_when_readings_arrive() {
    for (hub, rows) in [
        (Hub::Sound, &["audio.volume", "audio.muted", "audio.microphone_muted"][..]),
        (Hub::Home, &["vital-third", "quick bluetooth.powered", "no-favorites"]),
        (Hub::Hardware, &["hero-card"]),
    ] {
        let mut rt = app(AppState { active_hub: hub, ..AppState::default() }, (1040.0, 1400.0));
        assert!(placeholders(&rt) > 0, "{hub:?}");
        let place = |rt: &Runtime<AppState>, key: &str| {
            let end = format!("/{key}");
            rt.elements().iter().find(|e| e.path.ends_with(&end)).unwrap_or_else(|| panic!("{hub:?}: no {key}")).rect
        };
        let before: Vec<_> = rows.iter().map(|key| place(&rt, key)).collect();
        rt.state.metrics = machine(hub).metrics;
        settle(&mut rt);
        for (key, before) in rows.iter().zip(before) {
            let after = place(&rt, key);
            assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 0.6), "{key}: {before:?} to {after:?}");
        }
    }
}

/// How a change went is told in the room its row already has, so that nothing below it moves.
#[test]
fn nothing_moves_when_a_change_has_gone_through() {
    use atmos::pages::{self, Item};
    let mut told = 0;
    for &hub in Hub::ALL {
        for width in [560.0, 1040.0] {
            let mut rt = app(machine(hub), (width, 4000.0));
            for item in pages::of(hub).iter().flat_map(|section| section.items) {
                let works = match item {
                    Item::Set(metric, ..) if metric.writable() => vec![metric.name().to_string()],
                    _ => item.runs().iter().map(|run| run.button().key()).collect(),
                };
                for work in works {
                    let places = |rt: &Runtime<AppState>| -> Vec<_> {
                        let rows = rt.elements().into_iter().filter(|e| e.path.ends_with("/labels"));
                        rows.map(|e| (e.path.clone(), e.rect[1] + e.rect[3] / 2.0)).collect()
                    };
                    let before = places(&rt);
                    rt.state.metrics.fail(&work, "It was refused".into());
                    rt.invalidate();
                    settle(&mut rt);
                    told += usize::from(texts(&rt).contains(&"It was refused".into()));
                    for ((path, was), (_, now)) in before.iter().zip(places(&rt)) {
                        assert!(
                            (was - now).abs() < 0.6,
                            "{hub:?} at {width}: {path} went from {was} to {now} for {work}"
                        );
                    }
                    rt.state.metrics.forget(&work);
                    rt.invalidate();
                    settle(&mut rt);
                }
            }
        }
    }
    assert!(told > 100, "only {told} rows told anything");
}

/// A list shows whole on request. Only the rows around the window are there, but wherever the page
/// is scrolled to, the window is full of them and the page is as long as with all.
#[test]
fn a_long_list_is_built_where_it_is_looked_at() {
    const ALL: usize = 1500;
    let mut s = machine(Hub::Software);
    let rows: Vec<_> = (0..ALL)
        .map(|i| {
            // Every third has no line under its name, so rows aren't all as high.
            let about = if i % 3 == 0 { "" } else { "What it is for" };
            json!({"name": format!("package-{i}"), "version": "1", "about": about, "size": 1, "source": "Package"})
        })
        .collect();
    let packages = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
    let mut rt = app(s, (1040.0, 720.0));
    let find =
        |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
    let list = "/list software.packages rows";
    for _ in 0..20 {
        if find(&rt, "list software.packages more").is_some_and(|[_, y, ..]| y < 600.0) {
            break;
        }
        rt.wheel(700.0, 400.0, -100.0);
        settle(&mut rt);
    }
    assert!(texts(&rt).contains(&format!("Show all {ALL}")));
    press(&mut rt, "list software.packages more");

    let long = find(&rt, list).unwrap()[3];
    let hair = 1.0;
    let whole = (0..ALL).map(|i| if i % 3 == 0 { 44.0 } else { 56.0 } + hair).sum::<f32>() - hair;
    assert!((long - whole).abs() < 1.0, "{long} high, not {whole}");
    let mut seen = std::collections::BTreeSet::new();
    let steps = (whole / 500.0) as usize + 4;
    for _ in 0..steps {
        rt.wheel(700.0, 400.0, -500.0);
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        for room in ["/list software.packages rows/above", "/list software.packages rows/below"] {
            if let Some([_, y, _, h]) = find(&rt, room) {
                assert!(y + h <= 0.0 || y >= 720.0, "{room} is in view at {y}, {h} high");
            }
        }
        let now = find(&rt, list).unwrap()[3];
        assert!((now - long).abs() < 1.0, "from {long} to {now} high");
        let built: Vec<_> = texts(&rt).into_iter().filter(|t| t.starts_with("package-")).collect();
        assert!(built.len() < 80, "{} rows", built.len());
        seen.extend(built);
    }
    assert_eq!(seen.len(), ALL);

    // Not even a jump over most of it shows a hole.
    for jump in [40_000.0, -30_000.0, 1_000_000.0] {
        rt.wheel(700.0, 400.0, jump);
        rt.frame(1.0 / 60.0);
        for room in ["/list software.packages rows/above", "/list software.packages rows/below"] {
            let [_, y, _, h] = find(&rt, room).unwrap_or([0.0, -1.0, 0.0, 0.0]);
            assert!(y + h <= 0.0 || y >= 720.0, "{room} is in view after a jump of {jump}");
        }
    }
    rt.wheel(700.0, 400.0, -40_000.0);
    settle(&mut rt);

    // A search that leaves a few shows those, though the page was far down.
    rt.state.field("list software.packages").text = "package-77".into();
    rt.invalidate();
    settle(&mut rt);
    let left = texts(&rt).into_iter().filter(|t| t.starts_with("package-77")).count();
    assert_eq!(left, 12, "package-77 and 770 to 779, and what is typed");
}

/// The rows that a list's search finds show where, in the name and in the line under it, and stay as
/// wide as they were.
#[test]
fn a_list_shows_what_was_found() {
    let mut s = machine(Hub::Environment);
    let row = |i| json!({"name": format!("NAME_{i}"), "value": "over there", "mine": false});
    let rows: Vec<_> = (0..12).map(row).collect();
    let variables = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(variables).unwrap());
    let mut rt = app(s, (1040.0, 1400.0));
    let texts = |rt: &Runtime<AppState>| ["label", "hint"].map(|of| rect_of(rt, &format!("NAME_3 {of}")));
    // Which letters of a text have another color than most of them.
    let marked = |rt: &Runtime<AppState>, [x, y, w, h]: [f32; 4]| {
        let within = |r: &[f32; 4]| r[0] >= x - 2.0 && r[0] < x + w && r[1] >= y - 4.0 && r[1] + r[3] <= y + h + 4.0;
        let mut letters: Vec<_> =
            rt.instances.iter().filter(|i| within(&i.rect)).map(|i| (i.rect[0], i.fill)).collect();
        letters.sort_by(|a, b| a.0.total_cmp(&b.0));
        let count = |fill| letters.iter().filter(|letter| letter.1 == fill).count();
        letters.iter().map(|letter| 2 * count(letter.1) <= letters.len()).collect::<Vec<_>>()
    };
    let none = |marks: Vec<bool>| marks.len() > 4 && !marks.contains(&true);
    let before = texts(&rt);
    assert!(before.iter().all(|&rect| none(marked(&rt, rect))));

    press(&mut rt, "list environment.variables");
    write(&mut rt, "am");
    settle(&mut rt);
    assert_eq!(texts(&rt).map(|rect| rect[2]), before.map(|rect| rect[2]));
    assert_eq!(marked(&rt, texts(&rt)[0]), [false, true, true, false, false, false]);
    key(&mut rt, Key::Escape);
    write(&mut rt, "ove");
    settle(&mut rt);
    let [name, line] = texts(&rt);
    assert_eq!([name[2], line[2]], [before[0][2], before[1][2]]);
    assert!(none(marked(&rt, name)));
    let marks = marked(&rt, line);
    assert!(marks[..3] == [true; 3] && !marks[3..].contains(&true), "{marks:?}");
}

/// The keys of a shortcut and the value of a row show it too, as they are searched like the rest.
#[test]
fn a_list_shows_what_was_found_on_its_right() {
    // The colors of the letters of a text, from left to right.
    let letters = |rt: &Runtime<AppState>, end: &str| {
        let [x, y, w, h] = rect_of(rt, end);
        let within = |r: &[f32; 4]| r[0] >= x - 1.0 && r[0] < x + w && r[1] >= y - 1.0 && r[1] + r[3] <= y + h + 1.0;
        let mut all: Vec<_> = rt.instances.iter().filter(|i| within(&i.rect)).map(|i| (i.rect[0], i.fill)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|(_, color)| color).collect::<Vec<_>>()
    };
    let show = |hub, metric, rows: Vec<serde_json::Value>| {
        let mut s = machine(hub);
        s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        app(s, (1040.0, 1600.0))
    };

    let row = |i| json!({"id": format!("row-{i}"), "does": "Something", "keys": format!("Super + F{i}"), "also": ""});
    let mut rt = show(Hub::Keybindings, Metric::KeysShortcuts, (0..12).map(row).collect());
    let caps = |rt: &Runtime<AppState>, row: &str| {
        [0, 1].map(|i| letters(rt, &format!("{row}/control/keys/shortcut-0/cap-{i}/name")))
    };
    let plain = caps(&rt, "row-7");
    assert_eq!(plain.each_ref().map(Vec::len), [5, 2]);
    press(&mut rt, "list keys.shortcuts");
    write(&mut rt, "super+f7");
    settle(&mut rt);
    assert!(texts(&rt).contains(&"1 of 12".into()));
    let found = caps(&rt, "row-7");
    assert!(found.iter().zip(&plain).all(|(now, was)| now.iter().zip(was).all(|(now, was)| now != was)));

    let row = |i| json!({"name": format!("package-{i}"), "version": format!("1:1.2.{i}-1"), "about": "", "size": 24000, "source": "Package"});
    let mut rt = show(Hub::Software, Metric::SoftwarePackages, (0..12).map(row).collect());
    let value = "package-7 value";
    let plain = letters(&rt, value);
    press(&mut rt, "list software.packages");
    write(&mut rt, "1.2.7");
    settle(&mut rt);
    let changed: Vec<_> = letters(&rt, value).iter().zip(&plain).map(|(now, was)| now != was).collect();
    assert!(changed[..5] == [true; 5] && !changed[5..].contains(&true), "{changed:?}");
}

/// So do the options of a menu that is searched.
#[test]
fn a_menu_shows_what_was_found() {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
    s.metrics.put(Metric::SystemTimezone, zones);
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    settle(&mut rt);
    let colors = |rt: &Runtime<AppState>, name: &str| {
        let all = rt.elements();
        let of = all.iter().find(|e| e.path.contains("/listbox") && e.text.as_deref() == Some(name));
        let [x, y, w, h] = of.unwrap_or_else(|| panic!("no {name}")).rect;
        let within = |r: &[f32; 4]| r[0] >= x - 1.0 && r[0] < x + w && r[1] >= y - 1.0 && r[1] + r[3] <= y + h + 1.0;
        let mut all: Vec<_> =
            rt.instances.iter().filter(|i| within(&i.rect)).map(|i| i.fill.map(f32::to_bits)).collect();
        all.sort();
        all.dedup();
        all.len()
    };
    assert_eq!(colors(&rt, "Zone 3"), 1);
    // From the start of a word, and in the middle of one.
    write(&mut rt, "9");
    settle(&mut rt);
    assert_eq!((colors(&rt, "Zone 9"), colors(&rt, "Zone 19")), (2, 2));
}

/// Every search can be taken back with its cross, and goes on in the same field. A list says how much
/// it found, and what it was that nothing matched.
#[test]
fn a_search_can_be_taken_back() {
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).contains(&what.into());
    let mut s = machine(Hub::Environment);
    let rows: Vec<_> = (0..12).map(|i| json!({"name": format!("VAR_{i}"), "value": "x", "mine": false})).collect();
    let variables = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(variables).unwrap());
    let mut rt = app(s, (1040.0, 1400.0));
    let list = "list environment.variables";
    let typed = |rt: &Runtime<AppState>| (rt.state.typed(list).to_string(), rt.state.fields[list].focused);

    press(&mut rt, list);
    assert!(rt.find("clear").is_none(), "there is nothing to clear");
    assert!(announced(&rt).is_empty());
    write(&mut rt, "var_1");
    assert!(says(&rt, "3 of 12"), "VAR_1, VAR_10 and VAR_11");
    assert_eq!(announced(&rt), ["3 results"]);
    press(&mut rt, "clear");
    assert_eq!(typed(&rt), (String::new(), true));

    write(&mut rt, "Nope");
    assert!(says(&rt, "Nothing matches “Nope”") && says(&rt, "0 of 12"));
    assert_eq!(announced(&rt), ["Nothing matches “Nope”"]);
    press(&mut rt, "clear-search");
    assert_eq!(typed(&rt), (String::new(), true));

    // What is found once the field is left is no news.
    write(&mut rt, "var_11");
    assert_eq!(announced(&rt), ["1 result"]);
    key(&mut rt, Key::Tab);
    settle(&mut rt);
    assert!(says(&rt, "1 of 12") && announced(&rt).is_empty());
    press(&mut rt, "clear");

    // Escape does the same, and then leaves the field.
    write(&mut rt, "var");
    key(&mut rt, Key::Escape);
    assert_eq!(typed(&rt), (String::new(), true));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert_eq!(typed(&rt), (String::new(), false));

    press(&mut rt, "search");
    write(&mut rt, "zzz");
    assert!(says(&rt, "Nothing matches “zzz”. Try another word."));
    press(&mut rt, "clear");
    assert!(rt.state.search.focused && rt.state.search_query.is_empty() && rt.find("nav-home").is_some());
}

/// A shortcut is one cap for each key, and is still read out whole.
#[test]
fn shortcuts_are_drawn_as_keys() {
    let rt = app(machine(Hub::Keybindings), (1040.0, 1600.0));
    let row = |end: &str| {
        let all = rt.elements();
        let label = all.iter().find(|e| e.path.ends_with(&format!("{end}/control/keys"))).and_then(|e| e.label.clone());
        let caps = all.iter().filter(|e| e.path.contains(&format!("{end}/control/keys/")));
        (label.unwrap_or_default(), caps.filter_map(|e| e.text.clone()).collect::<Vec<_>>())
    };
    assert_eq!(
        row("Super + Shift + Q"),
        ("Super + Shift + Q".into(), ["Super", "Shift", "Q"].map(String::from).into())
    );
    assert_eq!(row("AudioMute"), ("Mute".into(), vec!["Mute".into()]));
}

/// Without atmosd nothing is on its way, so nothing may look as if it were, or keep the window
/// drawing.
#[test]
fn without_atmosd_nothing_pretends_to_load() {
    for &hub in Hub::ALL {
        let mut s = AppState { active_hub: hub, ..AppState::default() };
        s.metrics.lose(Some("atmosd is not running"));
        s.gone = Some((0.0, true));
        let rt = app(s, (1040.0, 3000.0));
        assert_eq!(placeholders(&rt), 0, "{hub:?}");
        assert!(rt.elements().iter().all(|e| e.loop_phase.is_none()), "{hub:?} keeps moving");
    }
}

/// Presses `key` and stops after the first frames, while what it opened is still on its way.
fn half_open(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

/// What finishes on its page is told there. What finishes after its page was left is told in a
/// toast, which leaves by itself unless it is about a failure or somebody is at it.
#[test]
fn what_was_left_under_way_is_told_in_a_toast() {
    const SPEED: u32 = 1_000_001;
    let start = |leave: bool| {
        let mut rt = app(machine(Hub::Network), (1040.0, 1400.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, "network.speed_test button");
        if leave {
            press(&mut rt, "nav-sound");
        }
        rt
    };
    let answer = |rt: &mut Runtime<AppState>, answer: Result<&str, &str>| {
        rt.state.metrics.answer(SPEED, answer.map(String::from).map_err(String::from));
        rt.invalidate();
        settle(rt);
    };
    let wait = |rt: &mut Runtime<AppState>, seconds: usize| (0..seconds * 60).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let told = |rt: &Runtime<AppState>| texts(rt).contains(&"512 Mbit/s down, 40 Mbit/s up".to_string());
    let good = Ok("512 Mbit/s down, 40 Mbit/s up");

    let mut rt = start(false);
    answer(&mut rt, good);
    assert!(told(&rt) && rt.state.toasts.is_empty(), "its row tells it");

    let mut rt = start(true);
    answer(&mut rt, good);
    assert!(told(&rt) && texts(&rt).contains(&"Speed test".into()));
    wait(&mut rt, 9);
    assert!(!told(&rt), "it stays");

    // It stays under the pointer, and a while longer.
    let mut rt = start(true);
    answer(&mut rt, good);
    let (x, y) = rt.find("toasts").unwrap();
    rt.pointer_move(x, y);
    wait(&mut rt, 12);
    assert!(told(&rt), "it left while it was read");
    rt.pointer_move(5.0, 5.0);
    wait(&mut rt, 3);
    assert!(told(&rt), "it left right after the pointer");
    wait(&mut rt, 2);
    assert!(!told(&rt));

    // So it does with the keyboard on one of its buttons, which is lost with it.
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
    };
    let on_it = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.contains("/toast-"));
    for by_pointer in [true, false] {
        let mut rt = start(true);
        answer(&mut rt, good);
        (0..80).for_each(|_| {
            if !on_it(&rt) {
                tab(&mut rt)
            }
        });
        assert!(on_it(&rt), "the keyboard doesn't get to it");
        wait(&mut rt, 15);
        assert!(told(&rt) && on_it(&rt), "it left with the keyboard on it");
        if by_pointer {
            rt.pointer_move(300.0, 300.0);
        } else {
            (0..2).for_each(|_| {
                if on_it(&rt) {
                    tab(&mut rt)
                }
            });
            assert!(!on_it(&rt));
        }
        wait(&mut rt, 3);
        assert!(told(&rt), "it left right after");
        wait(&mut rt, 2);
        assert!(!told(&rt));
    }

    // And until whoever is in another window is back.
    let mut rt = start(true);
    rt.window_focus(true);
    rt.window_focus(false);
    answer(&mut rt, good);
    wait(&mut rt, 30);
    assert!(told(&rt), "nobody saw it");
    rt.window_focus(true);
    wait(&mut rt, 3);
    assert!(told(&rt), "it left as they came back");
    wait(&mut rt, 2);
    assert!(!told(&rt));

    // A failure stays until it is closed, and leads to where it happened.
    for close in [true, false] {
        let mut rt = start(true);
        answer(&mut rt, Err("no connection"));
        wait(&mut rt, 20);
        assert_eq!(rt.state.toasts.len(), 1);
        press(&mut rt, if close { "toast-close" } else { "toast-show" });
        assert!(rt.state.toasts.is_empty());
        assert_eq!(rt.state.active_hub, if close { Hub::Sound } else { Hub::Network });
        assert_eq!(texts(&rt).contains(&"No connection".into()), !close, "its page tells it once more");
    }

    // Somebody who came back in time reads it on the page.
    let mut rt = start(true);
    press(&mut rt, "nav-network");
    answer(&mut rt, good);
    assert!(told(&rt) && rt.state.toasts.is_empty());
}

/// Why something failed stays in its row when the button that was pressed goes with it, until something
/// else is done there.
#[test]
fn a_service_says_why_it_failed() {
    let table = |state: &str| -> Reading {
        let (running, failed) = (state == "running", state == "failed");
        let row = json!({"name": "a.service", "about": "", "state": state, "running": running,
            "failed": failed, "at_start": true, "can_enable": true});
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap()
    };
    let put = |rt: &mut Runtime<AppState>, state: &str| {
        rt.state.metrics.put(Metric::ServicesUser, table(state));
        rt.invalidate();
        settle(rt);
    };
    let says =
        |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "A did not start: its program ended with an error");
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, table("running"));
    let mut rt = app(s, (1040.0, 1200.0));
    // The first button of its row: Restart, and Log and Start once it has failed.
    press(&mut rt, "list services.user a.service button 0");
    assert_eq!(asked(&mut rt)["key"], "services.restart");
    rt.state.metrics.answer(1_000_001, Err("a did not start: its program ended with an error".into()));
    put(&mut rt, "running");
    assert!(says(&rt));
    put(&mut rt, "failed");
    assert!(says(&rt), "why it failed is gone with the button");
    press(&mut rt, "list services.user a.service button 1");
    assert_eq!(asked(&mut rt)["key"], "services.start");
    assert!(!says(&rt), "it is no news any more");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    put(&mut rt, "running");
    assert!(!says(&rt), "it came back");
}

/// A toast about something in a list leads to its row, however far down that is, and also when the button
/// that was pressed is gone since.
#[test]
fn a_toast_leads_to_its_row() {
    let row = |i: usize, state: &str| {
        let (running, failed) = (state == "running", state == "failed");
        json!({"name": format!("unit{i:03}.service"), "about": "", "state": state, "running": running,
            "failed": failed, "at_start": true, "can_enable": true})
    };
    let table = |state: &str| -> Reading {
        let rows: Vec<_> = (0..150).map(|i| row(i, if i == 97 { state } else { "running" })).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    for now in ["running", "failed"] {
        let mut s = machine(Hub::Services);
        s.metrics.put(Metric::ServicesUser, table("running"));
        let mut rt = app(s, (1040.0, 800.0));
        rt.poll = Some(atmos::live::poll);
        let restart = atmos::metrics::Call::new(atmos::metrics::Action::ServicesRestart);
        rt.state.run(&restart.with("name", "unit097.service").with("user", true));
        rt.state.open(Hub::Sound);
        rt.state.metrics.answer(1_000_001, Err("a did not start: its program ended with an error".into()));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "toast-show");
        assert_eq!(rt.state.active_hub, Hub::Services);
        assert_eq!(rt.state.sought, None, "it isn't read yet");
        rt.state.metrics.put(Metric::ServicesUser, table(now));
        rt.state.metrics.put(Metric::ServicesSystem, table("running"));
        settle(&mut rt);
        assert_eq!(rt.state.sought.as_deref(), Some("list services.user unit097.service"));
        let [_, y, _, h] = rect_of(&rt, "/list services.user unit097.service");
        assert!(y > 50.0 && y + h < 770.0, "{now}: it is out of sight at {y}");
        // It says why once more, and the system's of the same name doesn't.
        let said = texts(&rt).iter().filter(|t| *t == "A did not start: its program ended with an error").count();
        assert_eq!(said, 1, "{now}");
        // Tab goes on from there.
        key(&mut rt, Key::Tab);
        let at = rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default();
        assert!(at.contains("unit097"), "{now}: the keyboard is at {at}");
    }
}

/// What takes something away asks in red, on a page as in a list, and says once what it is.
#[test]
fn a_confirmation_names_what_it_takes_away() {
    let asks = |hub, open: &str| {
        let mut s = machine(hub);
        let set_up: Reading =
            serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": "Set up"}})).unwrap();
        s.metrics.put(Metric::SecurityFingerprint, set_up);
        let mut rt = app(s, (1040.0, 1400.0));
        press(&mut rt, open);
        match &rt.state.overlay {
            Some(Overlay::Dialog(dialog)) => (dialog.title.clone(), dialog.danger),
            other => panic!("{open} opened {other:?}"),
        }
    };
    let fingerprint = "security.remove_fingerprint button";
    assert_eq!(asks(Hub::Security, fingerprint), ("Remove the fingerprint?".into(), true));
    assert_eq!(asks(Hub::Profiles, "profiles.save button"), ("Save the current settings".into(), false));
}

/// Somebody who comes back from a terminal sees what they did there.
#[test]
fn coming_back_to_the_window_reads_again() {
    let mut rt = app(machine(Hub::Security), (1040.0, 900.0));
    rt.window_focus(true);
    settle(&mut rt);
    rt.state.metrics.unsent.clear();
    rt.window_focus(false);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty(), "leaving asks for nothing");
    rt.window_focus(true);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), json!({"op": "metrics.refresh"}));
}

/// A button is there while it would do something. How it went is told even once it is gone.
#[test]
fn only_what_makes_sense_is_offered() {
    let now = |state: &str, value: Json| -> Reading {
        let values = if value.is_null() { json!({}) } else { json!({"": value}) };
        serde_json::from_value(json!({"state": state, "at": 1, "reason": "no reader", "values": values})).unwrap()
    };
    let (add, remove) = ("security.set_up_fingerprint button", "security.remove_fingerprint button");
    for (reading, can_add, can_remove) in [
        (now("ok", json!("Not set up")), true, false),
        (now("ok", json!("Set up")), false, true),
        (now("unavailable", Json::Null), false, false),
        // There is no telling, so either may be what helps.
        (now("failed", Json::Null), true, true),
    ] {
        let mut s = machine(Hub::Security);
        s.metrics.put(Metric::SecurityFingerprint, reading.clone());
        let rt = app(s, (1040.0, 1400.0));
        let there = (rt.find(add).is_some(), rt.find(remove).is_some());
        assert_eq!(there, (can_add, can_remove), "{reading:?}");
    }

    // Without a picture there is one to choose.
    let mut s = machine(Hub::Accounts);
    s.metrics.put(Metric::AccountsPicture, now("unavailable", Json::Null));
    assert!(app(s, (1040.0, 1400.0)).find("accounts.set_picture button").is_some());

    let mut s = machine(Hub::Capture);
    assert!(app(machine(Hub::Capture), (1040.0, 1400.0)).find("capture.stop button").is_none());
    s.metrics.put(Metric::CaptureRecording, now("ok", json!(true)));
    let mut rt = app(s, (1040.0, 1400.0));
    press(&mut rt, "capture.stop button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "capture.stop", "value": {}}));
    rt.state.metrics.answer(1_000_001, Err("it goes on".into()));
    rt.state.metrics.put(Metric::CaptureRecording, now("ok", json!(false)));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("capture.stop button").is_none() && texts(&rt).contains(&"It goes on".into()));
}

/// Menus and dialogs grow and fade in as one piece.
#[test]
fn what_opens_comes_in_one_piece() {
    for (hub, open, surface, inside) in [
        (Hub::System, "system.formats-trigger", "system.formats-menu", "/options"),
        (Hub::Profiles, "profiles.save button", "dialog-layer", "/dialog-cancel"),
    ] {
        let mut rt = app(machine(hub), (1040.0, 1400.0));
        half_open(&mut rt, open);
        let look = |rt: &Runtime<AppState>, end: &str| {
            let all = rt.elements();
            let e = all.iter().find(|e| e.path.contains(surface) && e.path.ends_with(end));
            let e = e.unwrap_or_else(|| panic!("no {end} in {surface}"));
            (e.opacity, e.scale)
        };
        let ((opacity, scale), (within, _)) = (look(&rt, surface), look(&rt, inside));
        assert!((0.05..0.95).contains(&opacity) && (0.94..1.0).contains(&scale), "{surface}: {opacity} {scale}");
        assert!((opacity - within).abs() < 0.01, "{surface} is at {opacity}, what is in it at {within}");
        settle(&mut rt);
        assert_eq!(look(&rt, surface), (1.0, 1.0));
    }
}

/// The window goes with the text size of the desktop, and works the same at any of them.
#[test]
fn everything_grows_with_the_text_size() {
    let rect = |rt: &Runtime<AppState>, end: &str| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
    };
    for size in [9.0, 12.0, 16.0, 20.0] {
        let zoom = (size / 12.0) as f32;
        let near = |a: f32, b: f32| (a - b).abs() < 1.0;
        let mut s = machine(Hub::System);
        text_size(&mut s, size);
        let (w, h) = (1040.0, 1000.0 * zoom);
        let mut rt = app(s, (w, h));
        let [x, y, width, height] = rect(&rt, "/window-row");
        assert!(near(x, 0.0) && near(y, 0.0) && near(width, w) && near(height, h), "{size}: {x} {y} {width} {height}");

        // A menu belongs to its button, and its options can be hit.
        let button = rect(&rt, "/system.formats-trigger");
        assert!(near(button[3], 28.0 * zoom), "{size}: a button {} high", button[3]);
        press(&mut rt, "system.formats-trigger");
        settle(&mut rt);
        let menu = rect(&rt, "system.formats-menu");
        let gap = (menu[1] - button[1] - button[3]).max(button[1] - menu[1] - menu[3]);
        assert!(near(gap, 4.0 * zoom), "{size}: a menu {gap} away");
        assert!(near(menu[0] + menu[2], button[0] + button[2]), "{size}: {menu:?} beside {button:?}");
        assert!(menu[1] >= 0.0 && menu[1] + menu[3] <= h, "{size}: {menu:?} leaves the window");
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none());

        // A slider goes where it is pressed.
        press(&mut rt, "nav-sound");
        settle(&mut rt);
        let [x, y, w, h] = rect(&rt, "audio.microphone_volume-slider");
        rt.pointer_down(x + w * 0.75, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x + w * 0.75, y + h / 2.0);
        settle(&mut rt);
        let volume = rt.state.metrics.number(Metric::AudioMicrophoneVolume).unwrap();
        assert!((74.0..=79.0).contains(&volume), "{size}: {volume}%");

        // A dialog is in the middle.
        press(&mut rt, "nav-profiles");
        settle(&mut rt);
        press(&mut rt, "profiles.save button");
        settle(&mut rt);
        let [x, y, w, h] = rect(&rt, "/dialog");
        assert!(near(x + w / 2.0, 520.0) && near(y + h / 2.0, 500.0 * zoom), "{size}: {x} {y} {w} {h}");
        assert!(near(w, 400.0 * zoom), "{size}: a dialog {w} wide");
    }
    // In a small window only as far as there is room: at the smallest there is, as usual.
    for (window, high) in [((560.0, 420.0), 28.0), ((700.0, 600.0), 35.0)] {
        let mut s = machine(Hub::Profiles);
        text_size(&mut s, 20.0);
        let button = rect(&app(s, window), "/profiles.save button");
        assert!((button[3] - high).abs() < 0.5, "{window:?}: a button {} high", button[3]);
    }
    // Before atmosd has said anything, it is as large as last time.
    let mut s = AppState::default();
    assert_eq!(s.zoom(), 1.0);
    s.prefs.text_size = Some(18.0);
    assert_eq!(s.zoom(), 1.5);
}

/// Whatever else is in their rows, switches and bars stand in a line.
#[test]
fn what_is_alike_lines_up() {
    let rights = |hub: Hub, end: &str| {
        let rt = app(machine(hub), (1040.0, 2400.0));
        let page = rt.elements().into_iter().filter(|e| e.path.ends_with(end));
        let ends: Vec<_> = page.map(|e| (e.rect[0], e.rect[0] + e.rect[2])).collect();
        assert!(ends.len() > 1, "{hub:?}: {} of {end}", ends.len());
        ends
    };
    let (_, line) = rights(Hub::Accessibility, "/switch")[0];
    for hub in [Hub::Accessibility, Hub::Applications, Hub::Services, Hub::Hooks, Hub::Workspaces, Hub::Security] {
        for (_, right) in rights(hub, "/switch") {
            assert!((right - line).abs() < 0.6, "{hub:?}: a switch ends at {right}, not {line}");
        }
    }
    // On a narrow page the names of settings are whole, and on one line: they wrap rather than end
    // in an ellipsis.
    for hub in [Hub::Idle, Hub::Input] {
        let rt = app(machine(hub), (560.0, 2400.0));
        let all = rt.elements();
        let names: Vec<_> =
            all.iter().filter(|e| e.path.contains("/labels/title/") && e.path.ends_with("label")).collect();
        assert!(names.len() > 5, "{hub:?}");
        assert!(names.iter().all(|e| e.rect[3] < 24.0), "{hub:?}: a name takes two lines");
    }
    let bars = rights(Hub::Disks, "/level-box");
    assert!(bars.iter().all(|bar| *bar == bars[0]), "{bars:?}");
}

/// Icons without a name beside them tell it in a tooltip, which covers none of the others.
#[test]
fn an_icon_tells_its_name() {
    let rect = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
    let shown = |rt: &Runtime<AppState>, name: &str| {
        rect(rt, "/tip").is_some()
            && rt.elements().iter().any(|e| e.path.contains("/tip/") && e.text.as_deref() == Some(name))
    };
    for size in [12.0, 16.0] {
        let mut s = machine(Hub::Home);
        text_size(&mut s, size);
        let mut rt = app(s, (700.0, 900.0));
        let icon = rect(&rt, "/nav-displays").unwrap();
        rt.pointer_move(icon[0] + 10.0, icon[1] + 10.0);
        settle(&mut rt);
        assert!(shown(&rt, "Displays"), "{size}");
        let [x, y, _, h] = rect(&rt, "/tip").unwrap();
        assert!(x >= icon[0] + icon[2], "{size}: it lies over the icons");
        assert!((y + h / 2.0 - icon[1] - icon[3] / 2.0).abs() < 1.0, "{size}: it isn't beside its icon");
        // The next one takes over, and choosing it is enough of an answer.
        let next = rect(&rt, "/nav-windows").unwrap();
        rt.pointer_move(next[0] + 10.0, next[1] + 10.0);
        settle(&mut rt);
        assert!(shown(&rt, "Windows") && !shown(&rt, "Displays"));
        press(&mut rt, "nav-windows");
        settle(&mut rt);
        assert!(rt.state.active_hub == Hub::Windows && rect(&rt, "/tip").is_none());
    }
    // With its name in sight an item needs none, and one that can be guessed takes a moment.
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let item = rect(&rt, "/nav-displays").unwrap();
    rt.pointer_move(item[0] + 10.0, item[1] + 10.0);
    settle(&mut rt);
    assert!(rect(&rt, "/tip").is_none());
    let star = rect(&rt, "/favorite").unwrap();
    rt.pointer_move(star[0] + 10.0, star[1] + 10.0);
    settle(&mut rt);
    assert!(shown(&rt, "Add to Favorites"));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(rect(&rt, "/tip").is_none());
}

/// Without favorites, their page says how to get some, in its middle, and lists the first at once.
#[test]
fn a_page_without_favorites_says_how_to_get_some() {
    for (window, size) in [((1040.0, 720.0), 12.0), ((560.0, 420.0), 20.0)] {
        let mut s = machine(Hub::Favorites);
        text_size(&mut s, size);
        let mut rt = app(s, window);
        let card = rect_of(&rt, "/nothing-yet");
        for part in ["badge", "words/title", "words/how"] {
            let [x, y, w, h] = rect_of(&rt, &format!("/nothing-yet/empty/{part}"));
            assert!((x + w / 2.0 - card[0] - card[2] / 2.0).abs() < 1.0, "{window:?}: {part} is off the middle");
            assert!(y > card[1] && y + h < card[1] + card[3], "{window:?}: {part}");
        }
        assert!(texts(&rt).contains(&"No favorites yet".into()));
        press(&mut rt, "nav-monitor");
        press(&mut rt, "favorite");
        press(&mut rt, "nav-favorites");
        // It can't be one itself, nor can Home, which lists them too.
        assert!(rt.find("favorite").is_none(), "{window:?}");
        assert!(rt.find("nothing-yet").is_none() && rt.find("open-monitor").is_some(), "{window:?}");
    }
}

/// The window is called after the page that is open, however it was come to.
#[test]
fn the_window_is_called_after_its_page() {
    let mut rt = app(machine(Hub::Sound), (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let title = |rt: &mut Runtime<AppState>| {
        settle(rt);
        rt.accessibility_json().to_string()
    };
    assert!(title(&mut rt).contains("Sound – Atmos"), "{}", &title(&mut rt)[..400]);
    press(&mut rt, "nav-displays");
    assert!(title(&mut rt).contains("Displays – Atmos"));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    assert!(title(&mut rt).contains("Sound – Atmos"));
}

/// A window that has nothing new to show doesn't draw, on any page, while another one is in use. In
/// one that is, only the dot at the top does, and not all of the time.
#[test]
fn a_page_at_rest_draws_nothing() {
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        for chart in atmos::pages::charts(hub, s.span) {
            let step_ms = 300_000;
            let history = History { from: 0, to: 86_400_000, step_ms, points: Default::default() };
            s.metrics.put_history(chart.metric, Ok(history));
        }
        let mut rt = app(s, (1040.0, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        (0..5).for_each(|_| settle(&mut rt));
        let drawn = (0..480).filter(|_| rt.frame(1.0 / 60.0)).count();
        assert!((60..=200).contains(&drawn), "{hub:?} draws {drawn} frames of 480");
        rt.state.away = true;
        (0..5).for_each(|_| settle(&mut rt));
        let drawn = (0..120).filter(|_| rt.frame(1.0 / 60.0)).count();
        assert_eq!((drawn, rt.wake_deadline()), (0, None), "{hub:?}");
    }
}

/// A favorite can be taken off in the list, too. It stays there until the page is left, so that it
/// can be put back where it was.
#[test]
fn a_favorite_is_taken_off_in_the_list() {
    let mut s = machine(Hub::Home);
    [Hub::Sound, Hub::Bar, Hub::Input].into_iter().for_each(|hub| s.toggle_favorite(hub));
    s.open(Hub::Favorites);
    let mut rt = app(s, (560.0, 720.0));
    let kept = |rt: &Runtime<AppState>| rt.state.prefs.favorites().collect::<Vec<_>>();
    let label = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("/star-sound")).and_then(|e| e.label).unwrap()
    };
    let places = |rt: &Runtime<AppState>| ["sound", "bar", "input"].map(|of| rect_of(rt, &format!("/open-{of}")));
    let before = places(&rt);
    // The star is beside the link, not on it.
    let star = rect_of(&rt, "/star-sound");
    assert!(before[0][0] + before[0][2] <= star[0] + 0.5);

    assert_eq!(label(&rt), "Remove from Favorites: Sound");
    press(&mut rt, "star-sound");
    assert_eq!((rt.state.active_hub, kept(&rt)), (Hub::Favorites, vec![Hub::Bar, Hub::Input]));
    assert_eq!((label(&rt).as_str(), places(&rt)), ("Add to Favorites: Sound", before));
    press(&mut rt, "star-sound");
    assert_eq!(kept(&rt), [Hub::Sound, Hub::Bar, Hub::Input]);

    press(&mut rt, "star-sound");
    press(&mut rt, "open-bar");
    assert_eq!(rt.state.active_hub, Hub::Bar);
    rt.state.open(Hub::Favorites);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("open-sound").is_none() && rt.find("open-input").is_some());
}

/// For Tab the sidebar is one stop, at the open page. From there the arrows open the others, and the
/// focus goes with them. However many they pass, going back is one step.
#[test]
fn the_sidebar_is_one_stop() {
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        let on = |rt: &Runtime<AppState>| {
            rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default()
        };
        let mut go = |key: Key, alt: bool, shift: bool| {
            rt.key(KeyEvent { key, mods: Mods { alt, shift, ..Mods::default() } });
            settle(&mut rt);
            (rt.state.active_hub, on(&rt), rt.state.behind.len())
        };
        go(Key::Tab, false, false);
        assert_eq!(go(Key::Tab, false, false), (Hub::Sound, "nav-sound".into(), 0));
        assert_eq!(go(Key::Tab, false, false).1, "favorite", "{width}");
        assert_eq!(go(Key::Tab, false, true).1, "nav-sound");

        let at = Hub::ALL.iter().position(|&hub| hub == Hub::Sound).unwrap();
        for step in 1..=3 {
            let to = Hub::ALL[at + step];
            assert_eq!(go(Key::Down, false, false), (to, format!("nav-{}", to.slug()), 1));
        }
        assert_eq!(go(Key::Up, false, false).0, Hub::ALL[at + 2]);
        assert_eq!(go(Key::Home, false, false), (Hub::ALL[0], format!("nav-{}", Hub::ALL[0].slug()), 1));
        assert_eq!((go(Key::Left, true, false).0, go(Key::Right, true, false).0), (Hub::Sound, Hub::ALL[0]), "{width}");
    }
}

/// Every way to step through the pages goes on from the last to the first, and back.
#[test]
fn the_pages_go_round() {
    let (first, last) = (Hub::ALL[0], Hub::ALL[Hub::ALL.len() - 1]);
    for in_sidebar in [false, true] {
        let keys: &[(Key, Key)] = if in_sidebar {
            &[(Key::Down, Key::Up), (Key::Right, Key::Left), (Key::Command('j'), Key::Command('k'))]
        } else {
            &[(Key::Down, Key::Up), (Key::Command('j'), Key::Command('k'))]
        };
        for (next, before) in keys {
            let mut rt = app(machine(last), (1040.0, 720.0));
            rt.on_key = Some(atmos::ui::on_key);
            if in_sidebar {
                (0..2).for_each(|_| key(&mut rt, Key::Tab));
                assert!(rt.elements().iter().any(|e| e.focused && e.path.ends_with(&format!("/nav-{}", last.slug()))));
            }
            for (way, to) in [(next, first), (next, Hub::ALL[1]), (before, first), (before, last)] {
                key(&mut rt, way.clone());
                settle(&mut rt);
                assert_eq!(rt.state.active_hub, to, "{way:?}, in the sidebar {in_sidebar}");
            }
        }
    }
}

/// Whoever moves the focus with the keys is told what an icon is, too, and how to do without it.
#[test]
fn the_focus_brings_the_tooltip() {
    let tip = |rt: &Runtime<AppState>| -> Vec<String> {
        rt.elements().into_iter().filter(|e| e.path.contains("/tip/")).filter_map(|e| e.text).collect()
    };
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(rt);
    };
    let mut s = machine(Hub::Home);
    s.open(Hub::Sound);
    // Narrow enough for the sidebar to be icons.
    let mut rt = app(s, (700.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..60 {
        tab(&mut rt);
        let all = rt.elements();
        let at = all.iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default();
        seen.insert(at, tip(&rt));
    }
    assert_eq!(seen["nav-sound"], ["Sound"]);
    assert_eq!(seen["back"], ["Back to Home", "Alt", "Left"]);
    assert_eq!(seen["favorite"], ["Add to Favorites"]);

    // Tab takes it away, and so does Escape. Passing by with the key held shows none.
    for _ in 0..60 {
        if !tip(&rt).is_empty() {
            break;
        }
        tab(&mut rt);
    }
    assert!(!tip(&rt).is_empty());
    key(&mut rt, Key::Tab);
    settle(&mut rt);
    assert!(tip(&rt).is_empty(), "{:?}", tip(&rt));
    rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(&mut rt);
    for _ in 0..60 {
        if !tip(&rt).is_empty() {
            break;
        }
        tab(&mut rt);
    }
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(tip(&rt).is_empty());
}

/// What is cut off is told in full by the same tooltip as everything else, and only then.
#[test]
fn what_is_cut_off_is_told_in_full() {
    let long = "A name so long that no row of any list in this window could ever hold all of it, whatever its width";
    let told = |rt: &mut Runtime<AppState>, end: &str| {
        let on = rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect;
        rt.pointer_move(on[0] + 5.0, on[1] + on[3] / 2.0);
        settle(rt);
        assert!(rt.help_tooltip().is_none(), "Rune shows one of its own");
        let tip = rt.elements().into_iter().find(|e| e.path.ends_with("/tip"))?.rect;
        let middle = |r: [f32; 4]| r[0] + r[2] / 2.0;
        assert!((middle(tip) - middle(on)).abs() < 1.0 || tip[0] + tip[2] > 1030.0, "{tip:?} isn't beside {on:?}");
        assert!((on[1] - tip[1] - tip[3]).abs() < 12.0, "{tip:?} isn't above {on:?}");
        rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text)
    };
    for size in [12.0, 16.0] {
        let mut s = machine(Hub::Accounts);
        text_size(&mut s, size);
        s.metrics.put(Metric::AccountsFullName, single(State::Ok, Value::Text(long.into())));
        let mut rt = app(s, (1040.0, 900.0));
        let name = format!("/{} value", Metric::AccountsFullName.name());
        assert_eq!(told(&mut rt, &name).as_deref(), Some(long), "{size}");
        let user = format!("/{} value", Metric::AccountsUser.name());
        assert_eq!(told(&mut rt, &user), None, "{size}: it is there in full");
    }
    // Rows of a list have the same parts, and each tells its own.
    let mut s = machine(Hub::Software);
    let row = |name: &str| json!({"name": name, "version": "1", "about": format!("{name}: {long}"), "size": 1.0, "source": "x"});
    let rows = [row("one"), row("two")];
    let rows = serde_json::from_value(json!(rows)).unwrap();
    s.metrics.put(Metric::SoftwarePackages, Reading { state: State::Ok, at: 1, rows, ..Reading::default() });
    let mut rt = app(s, (1040.0, 900.0));
    for name in ["one", "two"] {
        let hint = format!("/list software.packages {name} hint");
        assert_eq!(told(&mut rt, &hint), Some(format!("{name}: {long}")));
    }
}

/// Whatever search leads to is there on its page.
#[test]
fn what_search_finds_is_on_its_page() {
    for query in ["accent", "palette", "cpu", "wifi", "avatar", "uninstall", "gpu"] {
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

/// A page that was just opened scrolls with the keys, as in a browser, without anything on it having
/// the focus first.
#[test]
fn an_opened_page_scrolls_with_the_keys() {
    let space = || Key::Text(" ".into());
    let go = |rt: &mut Runtime<AppState>, k: Key, shift: bool| {
        rt.key(KeyEvent { key: k.clone(), mods: Mods { shift, ..Mods::default() } });
        rt.key_up(KeyEvent { key: k, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
        assert_eq!(rt.state.active_hub, Hub::Network);
        rt.state.scrolled.get()
    };
    let open = |hub| {
        let mut rt = app(machine(hub), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        rt
    };
    let mut rt = open(Hub::Network);
    let most = go(&mut rt, Key::End, false);
    assert!(most[1] > 300.0 && most[0] == most[1], "{most:?}");
    assert_eq!(go(&mut rt, Key::Home, false)[0], 0.0);
    // Opened from the sidebar, its entry there has the focus.
    let mut pressed = open(Hub::Bluetooth);
    press(&mut pressed, "nav-network");
    for rt in [&mut rt, &mut pressed] {
        let page = go(rt, Key::PageDown, false)[0];
        assert!(page > 300.0 && page < most[1], "{page}");
        assert_eq!(go(rt, Key::PageUp, false)[0], 0.0);
        assert_eq!(go(rt, space(), false)[0], page);
        assert_eq!(go(rt, space(), true)[0], 0.0);
    }

    // Where they mean something else, they still do.
    press(&mut rt, "search");
    write(&mut rt, "wifi ");
    key(&mut rt, Key::PageDown);
    settle(&mut rt);
    assert_eq!((rt.state.search_query.as_str(), rt.state.scrolled.get()[0]), ("wifi ", 0.0));
    key(&mut rt, Key::Escape);
    let page = go(&mut rt, Key::PageDown, false);
    press(&mut rt, "network.dns-trigger");
    assert_eq!(go(&mut rt, Key::Home, false), page);
    assert!(rt.state.overlay.is_some());
}

/// Whoever follows a link comes back to where they were on the page.
#[test]
fn going_back_leads_to_where_one_was() {
    let alt = |rt: &mut Runtime<AppState>, key: Key| {
        rt.key(KeyEvent { key, mods: Mods { alt: true, ..Mods::default() } });
        settle(rt);
    };
    let at = |rt: &Runtime<AppState>| rt.state.scrolled.get()[0];
    let mut s = machine(Hub::Software);
    let rows: Vec<_> = (0..300)
        .map(|i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"}))
        .collect();
    let packages: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::SoftwarePackages, packages.clone());
    s.shown.insert("list software.packages".into(), usize::MAX);
    let mut rt = app(s, (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    assert!(rt.find("back").is_some(), "it keeps its place");
    alt(&mut rt, Key::Left);
    assert_eq!(rt.state.active_hub, Hub::Software, "there is nothing to go back to");

    rt.wheel(700.0, 400.0, -4000.0);
    settle(&mut rt);
    let was = at(&rt);
    assert!(was > 3000.0, "{was}");
    // The sidebar is at the open page.
    rt.wheel(100.0, 400.0, 4000.0);
    settle(&mut rt);
    press(&mut rt, "nav-sound");
    assert_eq!((rt.state.active_hub, at(&rt)), (Hub::Sound, 0.0));

    // The readings come a moment after the page does.
    press(&mut rt, "back");
    assert_eq!(rt.state.active_hub, Hub::Software);
    rt.state.metrics.put(Metric::SoftwarePackages, packages.clone());
    for metric in atmos::pages::metrics(Hub::Software) {
        if rt.state.metrics.get(metric).state == State::Pending {
            rt.state.metrics.put(metric, reading(State::Unavailable, []));
        }
    }
    rt.invalidate();
    settle(&mut rt);
    assert!((at(&rt) - was).abs() < 1.0, "{} is not {was}", at(&rt));

    alt(&mut rt, Key::Right);
    assert_eq!(rt.state.active_hub, Hub::Sound);
    // With a slider in focus, too, whose value stays.
    rt.state.metrics.put(Metric::AudioVolume, reading(State::Ok, [(String::new(), 40.0)]));
    rt.invalidate();
    settle(&mut rt);
    let on_slider = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.role == "slider");
    for _ in 0..60 {
        if !on_slider(&rt) {
            key(&mut rt, Key::Tab);
            settle(&mut rt);
        }
    }
    assert!(on_slider(&rt));
    rt.state.metrics.unsent.clear();
    alt(&mut rt, Key::Left);
    assert_eq!(rt.state.active_hub, Hub::Software);
    assert!(rt.state.metrics.unsent.is_empty(), "the slider moved");

    // The buttons at the side of a mouse.
    for (button, hub) in [(PointerButton::Forward, Hub::Sound), (PointerButton::Back, Hub::Software)] {
        rt.button_down(700.0, 300.0, button);
        rt.frame(1.0 / 60.0);
        rt.button_up(700.0, 300.0, button);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, hub);
    }

    for (to, hub) in [("forward", Hub::Sound), ("back", Hub::Software)] {
        for _ in 0..90 {
            if !rt.elements().iter().any(|e| e.focused && e.path.ends_with(&format!("/{to}"))) {
                key(&mut rt, Key::Tab);
            }
        }
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, hub, "Enter on {to}");
    }

    // Walking past pages with the keyboard is one way, not many.
    let command = |rt: &mut Runtime<AppState>, c: char| {
        rt.key(KeyEvent { key: Key::Command(c), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
        settle(rt);
    };
    (0..3).for_each(|_| command(&mut rt, 'j'));
    assert_ne!(rt.state.active_hub, Hub::Software);
    alt(&mut rt, Key::Left);
    assert_eq!(rt.state.active_hub, Hub::Software);
}

/// The readings of a chart are there for the keyboard and for who can't see them, too.
#[test]
fn a_chart_is_read_from_the_keyboard() {
    let points = [0, 1, 2, 50, 287].map(|i| [f64::from(i) * 300_000.0, f64::from(i), 0.0, 100.0]);
    let history =
        History { from: 0, to: 86_400_000, step_ms: 300_000, points: [(String::new(), points.to_vec())].into() };
    let mut s = machine(Hub::Monitor);
    s.metrics.put_history(Metric::CpuUsage, Ok(history.clone()));
    s.metrics.put_history(Metric::SystemLoad, Ok(history));
    let mut rt = app(s, (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let on = |rt: &Runtime<AppState>| {
        let path = rt.elements().into_iter().find(|e| e.focused)?.path;
        Some(path.rsplit('/').next()?.to_string())
    };
    let tip = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.path.ends_with("chart-tip/at-0/value")).and_then(|e| e.text)
    };
    let heard = |rt: &Runtime<AppState>, what: &str| rt.accessibility_json().to_string().contains(what);
    let go = |rt: &mut Runtime<AppState>, to: Key| {
        key(rt, to);
        settle(rt);
    };

    press(&mut rt, "span-Day");
    go(&mut rt, Key::Tab);
    assert_eq!(on(&rt).as_deref(), Some("chart cpu.usage card"));
    assert_eq!(tip(&rt), None, "reaching it reads nothing yet");
    // The latest first, then back over the gap, and no further than the ends.
    for (to, want) in [
        (Key::Left, "287%"),
        (Key::Right, "287%"),
        (Key::Left, "50%"),
        (Key::Left, "2%"),
        (Key::Right, "50%"),
        (Key::Home, "0%"),
        (Key::Left, "0%"),
        (Key::Right, "1%"),
        (Key::End, "287%"),
    ] {
        go(&mut rt, to.clone());
        assert_eq!(tip(&rt).as_deref(), Some(want), "{to:?}");
        assert!(heard(&rt, &format!("Processor {want}")), "{to:?} isn't said");
    }
    go(&mut rt, Key::Escape);
    assert_eq!(tip(&rt), None);
    assert!(!heard(&rt, "Processor 287%"));
    assert_eq!(on(&rt).as_deref(), Some("chart cpu.usage card"), "it keeps the focus");

    // Up and Down go from chart to chart, and what was open closes.
    go(&mut rt, Key::Left);
    go(&mut rt, Key::Down);
    assert_eq!((on(&rt).as_deref(), tip(&rt)), (Some("chart system.load card"), None));
    go(&mut rt, Key::Left);
    assert!(tip(&rt).is_some());
    // For Tab they are one stop, and it leads back to the same one.
    go(&mut rt, Key::Tab);
    assert!(!on(&rt).unwrap().starts_with("chart "), "{:?}", on(&rt));
    assert_eq!(tip(&rt), None);
    rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(on(&rt).as_deref(), Some("chart system.load card"));
    // The pointer takes over, wherever it moves.
    go(&mut rt, Key::Left);
    assert!(tip(&rt).is_some());
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_eq!(tip(&rt), None);
    // Shortcuts of the window still work from here.
    go(&mut rt, Key::Left);
    go(&mut rt, Key::Text("/".into()));
    assert!(rt.state.search.focused && tip(&rt).is_none());
}

/// A chart without a line says why in its middle.
#[test]
fn a_blank_chart_says_why() {
    let empty = History { from: 0, to: 86_400_000, step_ms: 300_000, points: Default::default() };
    let cases = [(Ok(empty), "Nothing recorded yet"), (Err("no disk".to_string()), "No disk")];
    for (history, want) in cases {
        let mut s = machine(Hub::Monitor);
        s.metrics.put_history(Metric::CpuUsage, history);
        let mut rt = app(s, (1040.0, 6000.0));
        let find = |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end));
        let plot = find(&rt, "/chart cpu.usage").unwrap().rect;
        let said = find(&rt, "/chart cpu.usage blank").unwrap();
        assert_eq!(said.text.as_deref(), Some(want));
        let middle = |r: [f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let (a, b) = (middle(plot), middle(said.rect));
        assert!((a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0, "{want}: {a:?} {b:?}");
        // There is nothing to point at.
        rt.pointer_move(a.0, a.1);
        settle(&mut rt);
        assert!(rt.state.hovered.is_none() && find(&rt, "chart-tip").is_none());
    }
}

/// A chart that is being read looks like all else that is, and is as high as with its lines.
#[test]
fn a_chart_keeps_its_height_when_it_is_read() {
    for (width, columns) in [(1040.0, 2), (480.0, 1)] {
        let names = ["AMD Radeon RX 6900 XT", "AMD Radeon RX 6900 XT hot spot", "WD_BLACK SN850X 1000GB"];
        let mut s = machine(Hub::Monitor);
        let now = names.iter().map(|name| (name.to_string(), 40.0));
        s.metrics.put(Metric::SensorsTemperature, reading(State::Ok, now));
        let mut rt = app(s, (width, 6000.0));
        let find = |rt: &Runtime<AppState>, end: &str| rt.elements().into_iter().find(|e| e.path.ends_with(end));
        let of = [(Metric::CpuUsage, vec![""]), (Metric::SensorsTemperature, names.to_vec())];
        let heights = |rt: &Runtime<AppState>| {
            of.each_ref().map(|(m, _)| find(rt, &format!("/chart {} card", m.name())).unwrap().rect[3])
        };
        let before = heights(&rt);
        for (metric, _) in &of {
            let plot = find(&rt, &format!("/chart {}", metric.name())).unwrap();
            assert_eq!(plot.fill.a, 0.0, "two layers");
            assert!(find(&rt, &format!("/chart {}/reading", metric.name())).unwrap().fill.a > 0.0);
            let told = find(&rt, &format!("/chart {} card", metric.name())).unwrap().label.unwrap();
            assert!(told.ends_with("Reading"), "{told}");
        }
        for (metric, names) in &of {
            let points = [0, 1, 2].map(|i| [f64::from(i) * 300_000.0, 20.0, 10.0, 60.0]).to_vec();
            let points = names.iter().map(|name| (name.to_string(), points.clone())).collect();
            let history = History { from: 0, to: 86_400_000, step_ms: 300_000, points };
            rt.state.metrics.put_history(*metric, Ok(history));
        }
        rt.invalidate();
        settle(&mut rt);
        let after = heights(&rt);
        assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 0.6), "{before:?} to {after:?}");

        // The names are below each other, and whole.
        let all = rt.elements();
        let entries: Vec<_> = all.iter().filter(|e| e.path.contains("/legend/") && e.path.ends_with("/name")).collect();
        let mut lefts: Vec<_> = entries.iter().map(|e| e.rect[0].round() as i32).collect();
        lefts.sort_unstable();
        lefts.dedup();
        assert_eq!((entries.len(), lefts.len()), (3, columns), "{lefts:?}");
        for e in entries {
            let needs = rune::text::advance(e.text.as_deref().unwrap(), atmos::theme::type_::HINT);
            assert!(e.rect[2] + 1.0 >= needs, "{:?} has {} of {needs}", e.text, e.rect[2]);
        }
    }
}

/// An address or a version is one press away from the clipboard, and any value or error can be
/// selected.
#[test]
fn what_is_needed_elsewhere_can_be_copied() {
    let taken = |rt: &mut Runtime<AppState>| rt.copy_request.take().map(|copy| copy.content().text().to_string());
    let mut s = machine(Hub::Network);
    s.metrics.put(Metric::NetworkAddress, single(State::Ok, Value::Text("192.0.2.7".into())));
    let mut rt = app(s, (1040.0, 2000.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let button = "network.address copy";
    let icon =
        |rt: &Runtime<AppState>, end: &str| rt.elements().iter().any(|e| e.path.ends_with(&format!("/{button}/{end}")));
    assert!(icon(&rt, "icon"));
    let (x, y) = rt.find(button).unwrap();
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    (0..10).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert_eq!(taken(&mut rt).as_deref(), Some("192.0.2.7"));
    assert!(icon(&rt, "done"), "it doesn't say so");
    (0..180).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert!(icon(&rt, "icon"), "it says so for good");
    // From the keyboard, too.
    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with(button));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    key(&mut rt, Key::Enter);
    assert_eq!(taken(&mut rt).as_deref(), Some("192.0.2.7"));

    // The values of all rows still end at the same edge.
    let ends: Vec<_> = rt
        .elements()
        .iter()
        .filter(|e| e.path.ends_with("network.address value") || e.path.ends_with("network.received value"))
        .map(|e| (e.rect[0] + e.rect[2]).round())
        .collect();
    assert!(ends.len() == 2 && ends[0] == ends[1], "{ends:?}");

    // A double click selects a word, and Ctrl+C copies it.
    let (x, y) = rt.find("network.received value").unwrap();
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }
    rt.key(KeyEvent { key: Key::Command('c'), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
    settle(&mut rt);
    let row = rt.elements().into_iter().find(|e| e.path.ends_with("network.received value")).unwrap();
    let name = row.text.unwrap();
    let copied = taken(&mut rt).expect("nothing was copied");
    assert!(name.contains(&copied) && !copied.is_empty(), "{copied:?} of {name:?}");
}

/// With no room below, a menu opens above and stays there while its options are searched.
#[test]
fn a_menu_keeps_its_side() {
    let state = || {
        let mut s = machine(Hub::System);
        let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
        zones.options =
            (0..40).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
        s.metrics.put(Metric::SystemTimezone, zones);
        s
    };
    let place = |rt: &Runtime<AppState>, end: &str| {
        rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
    };
    let low = place(&app(state(), (1040.0, 1400.0)), "system.timezone-trigger")[1];
    // The lower window has room below for what the search leaves, but not for all options.
    for (height, up) in [(1400.0, false), (low + 170.0, true)] {
        let mut rt = app(state(), (1040.0, height));
        press(&mut rt, "system.timezone-trigger");
        let mut at = None;
        for query in ["", "zone 27", "mars"] {
            write(&mut rt, query);
            let ([_, y, _, h], [_, top, _, tall]) =
                (place(&rt, "system.timezone-trigger"), place(&rt, "system.timezone-menu"));
            let gap = if up { y - (top + tall) } else { top - (y + h) };
            assert!((gap - 4.0).abs() < 0.6, "{height} {query:?}: trigger at {y}, menu {top} to {}", top + tall);
            // The field that is typed in stays where it is.
            let field = place(&rt, "/menu-find-box")[1];
            assert!((*at.get_or_insert(field) - field).abs() < 0.6, "{height} {query:?}: the field moves to {field}");
        }
    }
}

/// A long menu is worked from its search field: it opens at the choice of now, and the arrows and
/// the pointer move one highlight, which Enter chooses.
#[test]
fn a_searched_menu_is_worked_from_the_keyboard() {
    let open = || {
        let mut s = machine(Hub::System);
        let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
        zones.options =
            (0..400).map(|i| atmos::metrics::Offered::new(format!("Zone/{i}"), format!("Zone {i}"))).collect();
        zones.values = [(String::new(), Value::Text("Zone/303".into()))].into();
        s.metrics.put(Metric::SystemTimezone, zones);
        let mut rt = app(s, (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        rt
    };
    let typing = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("/menu-find"));
    let in_view = |rt: &Runtime<AppState>, option: &str| {
        let all = rt.elements();
        let rect = |end: &str| all.iter().find(|e| e.path.ends_with(end)).map(|e| e.rect);
        let [_, top, _, tall] = rect("/listbox").unwrap();
        rect(&format!("/{option}")).is_some_and(|[_, y, _, h]| y >= top && y + h <= top + tall)
    };
    let chosen = |value: &str| json!({"op": "metrics.set", "key": "system.timezone", "value": value});

    // It opens at the choice of now, builds little more than what is in view, and Enter keeps it.
    let mut rt = open();
    assert!(in_view(&rt, "option-Zone∕303") && typing(&rt));
    let built = rt.elements().iter().filter(|e| e.role == "option").count();
    assert!((8..100).contains(&built), "{built} options are built");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "Enter changed the time zone");

    // The arrows move from there, and what they reach comes into view.
    let mut rt = open();
    key(&mut rt, Key::Up);
    (0..3).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert!(in_view(&rt, "option-Zone∕329") && typing(&rt));
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/329"));

    // Options that scroll by under a pointer at rest don't take the highlight.
    let mut rt = open();
    let (x, y) = rt.find("option-Zone∕304").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.pointed.as_deref(), Some("Zone/304"));
    (0..3).for_each(|_| key(&mut rt, Key::PageDown));
    settle(&mut rt);
    assert_eq!(rt.state.pointed.as_deref(), Some("Zone/331"));

    // A search starts over at its first match, and stops at its last.
    let mut rt = open();
    write(&mut rt, "zone 27");
    assert!(in_view(&rt, "option-Zone∕27"));
    (0..40).for_each(|_| key(&mut rt, Key::Down));
    settle(&mut rt);
    assert!(in_view(&rt, "option-Zone∕279"));
    (0..40).for_each(|_| key(&mut rt, Key::Up));
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/27"));

    // The pointer moves the same highlight, and the keyboard stays in the field.
    let mut rt = open();
    let (x, y) = rt.find("option-Zone∕305").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.pointed.as_deref(), Some("Zone/305"));
    assert!(typing(&rt), "the pointer took the keyboard from the field");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), chosen("Zone/306"));
}

const LONG: &str = "Family 17h/19h HD Audio Controller Analog Stereo and Digital Surround 5.1 (IEC958)";

/// A state whose time zone has these options, the chosen one among them.
fn choices(labels: &[String], now: &str) -> AppState {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = labels.iter().map(|l| atmos::metrics::Offered::new(l.as_str(), l.as_str())).collect();
    zones.values = [(String::new(), Value::Text(now.into()))].into();
    s.metrics.put(Metric::SystemTimezone, zones);
    s
}

fn rect_of(rt: &Runtime<AppState>, end: &str) -> [f32; 4] {
    rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
}

/// A short menu has no search field: letters lead to an option, and so do the keys for the ends.
#[test]
fn a_short_menu_is_worked_from_the_keyboard() {
    let names: Vec<_> = ["Alpha", "Beta", "Bravo", "Charlie", "Delta"].map(String::from).into();
    let last = Key::Text("d".into());
    for (keys, want) in [
        (vec![last], "Delta"),
        (vec![Key::Text("b".into())], "Beta"),
        (vec![Key::Text("b".into()), Key::Text("r".into())], "Bravo"),
        (vec![Key::Home], "Alpha"),
        (vec![Key::End], "Delta"),
        (vec![Key::PageUp], "Alpha"),
        (vec![Key::PageDown], "Delta"),
        (vec![Key::Down], "Delta"),
        (vec![Key::Up, Key::Up], "Beta"),
    ] {
        let mut rt = app(choices(&names, "Charlie"), (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        keys.iter().for_each(|to| key(&mut rt, to.clone()));
        settle(&mut rt);
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none(), "{keys:?} choose nothing");
        assert_eq!(asked(&mut rt)["value"], want, "{keys:?}");
    }
}

/// The keys for the ends lead to the first and the last option of a searched menu, and words are
/// found in any order.
#[test]
fn a_searched_menu_has_ends_and_finds_words() {
    let mut names: Vec<_> = (0..40).map(|i| format!("Zone {i}")).collect();
    names[20] = "Europe/Copenhagen".into();
    let open = || {
        let mut rt = app(choices(&names, "Zone 5"), (1040.0, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        rt
    };
    for (to, want) in [(Key::End, "Zone 39"), (Key::Home, "Zone 0")] {
        let mut rt = open();
        key(&mut rt, to);
        settle(&mut rt);
        let ([_, top, _, tall], [_, y, _, h]) = (rect_of(&rt, "/listbox"), rect_of(&rt, &format!("/option-{want}")));
        assert!(y >= top && y + h <= top + tall, "{want} is out of view");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt)["value"], want);
    }
    let mut rt = open();
    write(&mut rt, "copen  eur");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], "Europe/Copenhagen");
    // With a slip of the finger, too.
    let mut rt = open();
    write(&mut rt, "copenahgen");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], "Europe/Copenhagen");
    // Nothing found: it says so, and Enter chooses nothing.
    let mut rt = open();
    write(&mut rt, "mars");
    assert!(texts(&rt).contains(&"Nothing matches “mars”".into()));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_some() && rt.state.metrics.unsent.is_empty());
}

/// Long names can be read whole: short menus wrap them, and searched ones tell the highlighted
/// one beside the menu, for the pointer and the keyboard alike.
#[test]
fn long_options_can_be_read_whole() {
    let tip = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let what = all.iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text.clone());
        what.map(|what| (what, all.iter().find(|e| e.path.ends_with("/tip")).unwrap().rect))
    };
    for (w, size) in [(1040.0, 12.0), (560.0, 12.0), (1040.0, 19.0)] {
        // A short menu.
        let mut s = choices(&["One".into(), LONG.into(), "Three".into()], "One");
        text_size(&mut s, size);
        let mut rt = app(s, (w, 1200.0));
        press(&mut rt, "system.timezone-trigger");
        let menu = rect_of(&rt, "system.timezone-menu");
        assert!(menu[0] >= 0.0 && menu[0] + menu[2] <= w, "{menu:?} leaves a window {w} wide");
        let of = |name: &str| rect_of(&rt, &format!("option-{name}"));
        let (one, long, three) = (of("One"), of(&LONG.replace('/', "∕")), of("Three"));
        assert!(long[3] > one[3] * 1.4, "the long name is cut off: {long:?} and {one:?}");
        assert!(long[1] >= one[1] + one[3] && three[1] >= long[1] + long[3]);

        let mut names: Vec<_> = (0..40).map(|i| format!("Zone {i}")).collect();
        names[2] = LONG.into();
        let open = || {
            let mut s = choices(&names, "Zone 1");
            text_size(&mut s, size);
            let mut rt = app(s, (w, 1200.0));
            press(&mut rt, "system.timezone-trigger");
            rt
        };
        let mut rt = open();
        assert_eq!(tip(&rt), None, "nothing is cut off yet");
        key(&mut rt, Key::Down);
        settle(&mut rt);
        let (what, [x, y, tw, th]) = tip(&rt).expect("the keyboard tells nothing");
        assert_eq!(what, LONG);
        assert!(x >= 0.0 && x + tw <= w);
        let words = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).unwrap().rect;
        assert!(words[2] <= tw && words[3] <= th, "the words {words:?} leave their box, {tw} by {th}");
        let find = rect_of(&rt, "/menu-find-box");
        let menu = rect_of(&rt, "system.timezone-menu");
        let beside = x + tw <= menu[0] || x >= menu[0] + menu[2];
        assert!(beside || y >= find[1] + find[3] || y + th <= find[1], "it covers the search field");
        assert_eq!(beside, w > 1000.0 && size == 12.0);
        key(&mut rt, Key::Down);
        settle(&mut rt);
        assert_eq!(tip(&rt), None, "it stays for an option that isn't cut off");

        let mut rt = open();
        let (x, y) = rt.find(&format!("option-{}", LONG.replace('/', "∕"))).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(tip(&rt).map(|(what, _)| what).as_deref(), Some(LONG));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!((tip(&rt), asked(&mut rt)["value"].as_str()), (None, Some(LONG)));
    }
}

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

/// Whoever scrolls a long list on and then goes on with the keyboard goes on where they were.
#[test]
fn a_long_list_keeps_the_focus_when_it_scrolls_away() {
    let focused = |rt: &Runtime<AppState>| {
        let e = rt.elements().into_iter().find(|e| e.focused)?;
        let row = e.path.split("rows/list software.packages ").nth(1)?.split('/').next()?.to_string();
        Some((row, e.rect[1]))
    };
    let on = |rt: &Runtime<AppState>, row: &str| {
        let (now, y) = focused(rt).unwrap_or_else(|| panic!("the focus is not in the list, but was on {row}"));
        assert_eq!(now, row);
        y
    };
    let shift_tab = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        settle(rt);
    };
    for size in [12.0, 15.0] {
        let mut s = machine(Hub::Software);
        let rows: Vec<_> = (0..1500)
            .map(|i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"}))
            .collect();
        let packages = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
        s.shown.insert("list software.packages".into(), usize::MAX);
        text_size(&mut s, size);
        let mut rt = app(s, (1040.0, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        let mut tabs = 0;
        while focused(&rt).is_none() {
            key(&mut rt, Key::Tab);
            settle(&mut rt);
            tabs += 1;
            assert!(tabs < 60, "Tab never reaches the list");
        }
        // On the first row, which Tab came to from outside the list, and then on others.
        for (row, by) in [(0, -30_000.0), (1, -3000.0), (2, -1_000_000.0)] {
            on(&rt, &format!("package-{row}"));
            rt.wheel(700.0, 400.0, by);
            settle(&mut rt);
            assert!(on(&rt, &format!("package-{row}")) < 0.0, "still in view");
            assert!(texts(&rt).iter().filter(|t| t.starts_with("package-")).count() < 80);
            key(&mut rt, Key::Tab);
            settle(&mut rt);
            let y = on(&rt, &format!("package-{}", row + 1));
            assert!((0.0..720.0).contains(&y), "the row with the focus is at {y}");
        }
        rt.wheel(700.0, 400.0, -30_000.0);
        settle(&mut rt);
        shift_tab(&mut rt);
        on(&rt, "package-2");

        // Pressed with the pointer, too.
        rt.wheel(700.0, 400.0, -20_000.0);
        settle(&mut rt);
        let button = |e: &rune::ElementInfo| e.path.ends_with("button 0") && (200.0..500.0).contains(&e.rect[1]);
        let e = rt.elements().into_iter().find(button).unwrap();
        let row = e.path.split("rows/list software.packages ").nth(1).unwrap().split('/').next().unwrap().to_string();
        let at = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
        rt.pointer_down(at.0, at.1);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(at.0, at.1);
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        on(&rt, &row);
        rt.wheel(700.0, 400.0, 10_000.0);
        settle(&mut rt);
        on(&rt, &row);
    }
}

/// Enter presses what has the focus, as Space does, but for what is only disabled for now.
#[test]
fn enter_presses_what_has_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        let on = rt.elements().into_iter().find(|e| e.focused);
        on.map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap_or_default()
    };
    let reach = |rt: &mut Runtime<AppState>, to: &str| {
        for _ in 0..90 {
            if focused(rt) == to {
                return;
            }
            key(rt, Key::Tab);
        }
        panic!("Tab doesn't reach {to}");
    };
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    reach(&mut rt, "favorite");
    key(&mut rt, Key::Enter);
    assert!(rt.state.prefs.is_favorite(Hub::System));
    reach(&mut rt, "system.automatic_updates");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["key"], "system.automatic_updates");

    // Closing a menu or a dialog gives the focus back to what opened it.
    for (hub, opener) in [(Hub::Input, "input.caps_lock-trigger"), (Hub::System, "system.hostname button")] {
        for by in [Key::Enter, Key::Text(" ".into())] {
            for outside in [false, true] {
                let mut rt = app(machine(hub), (1040.0, 1200.0));
                reach(&mut rt, opener);
                key(&mut rt, by.clone());
                settle(&mut rt);
                assert!(rt.state.overlay.is_some(), "{by:?} doesn't press {opener}");
                if outside {
                    rt.pointer_down(1000.0, 10.0);
                    rt.frame(1.0 / 60.0);
                    rt.pointer_up(1000.0, 10.0);
                } else {
                    key(&mut rt, Key::Escape);
                }
                settle(&mut rt);
                assert!(rt.state.overlay.is_none());
                assert_eq!(focused(&rt), opener);
            }
        }
    }

    // In a dialog, Enter on Cancel takes back rather than goes on.
    let button = "list software.packages package-3 button 0";
    let packages = || {
        let mut s = machine(Hub::Software);
        let row =
            |i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"});
        let rows: Vec<_> = (0..9).map(row).collect();
        let packages = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
        app(s, (1040.0, 1200.0))
    };
    let mut rt = packages();
    press(&mut rt, button);
    reach(&mut rt, "dialog-cancel");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());
    // The button waits for what it started, and still has the focus.
    press(&mut rt, button);
    reach(&mut rt, "dialog-accept");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "software.remove");
    assert_eq!(focused(&rt), button);
    for by in [Key::Enter, Key::Text(" ".into())] {
        key(&mut rt, by);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none(), "it is pressed while it waits");
    }
}

/// As many toasts as there can be, each with a reason that goes on and on, fit in a small window.
/// Pointing at one tells the rest of it.
#[test]
fn long_toasts_leave_room_for_each_other() {
    let reason =
        format!("couldn't write /home/user/{}report.txt: no space left on device", "a-long-folder/".repeat(12));
    let mut s = machine(Hub::Home);
    let toast = |key: &str, hub| Toast { key: key.into(), hub, text: reason.clone(), failed: true, until: None };
    s.toasts = vec![
        toast("diagnostics.save", Hub::Diagnostics),
        toast("network.speed_test", Hub::Network),
        toast("software.add", Hub::Software),
    ];
    let mut rt = app(s, (560.0, 420.0));
    let [_, y, _, h] = rt.elements().into_iter().find(|e| e.path.ends_with("/toasts")).unwrap().rect;
    assert!(y >= 0.0 && y + h <= 420.0, "from {y}, {h} high");
    let on = rt.elements().into_iter().find(|e| e.path.ends_with("/toast software.add text")).unwrap().rect;
    rt.pointer_move(on[0] + 5.0, on[1] + 5.0);
    settle(&mut rt);
    let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text).unwrap();
    assert!(tip.starts_with("Couldn't write") && tip.ends_with("left on device"), "{tip}");
}

/// Windows as low and as narrow as they get, with the largest text.
const SMALL: [(f32, f32); 5] = [(560.0, 420.0), (700.0, 420.0), (1040.0, 420.0), (560.0, 300.0), (1040.0, 300.0)];

fn long_reason() -> String {
    format!("couldn't write /home/user/{}report.txt: no space left on device", "a-long-folder/".repeat(12))
}

/// Toasts stay on the page in a small window, too: beside the sidebar, and below the title bar,
/// however little the bar about a change leaves them.
#[test]
fn toasts_stay_on_the_page_in_a_small_window() {
    for window in SMALL {
        for (searching, trial) in [(false, false), (true, false), (false, true)] {
            let mut s = machine(Hub::Home);
            text_size(&mut s, 20.0);
            if searching {
                s.open_search();
            }
            if trial {
                on_trial(&mut s);
            }
            let toast = |key: &str, hub| Toast { key: key.into(), hub, text: long_reason(), failed: true, until: None };
            s.toasts = vec![
                toast("diagnostics.save", Hub::Diagnostics),
                toast("network.speed_test", Hub::Network),
                toast("software.add", Hub::Software),
            ];
            let mut rt = app(s, window);
            settle(&mut rt);
            let (page, toasts, last) =
                (rect_of(&rt, "/page-area"), rect_of(&rt, "/toasts"), rect_of(&rt, "/toast software.add"));
            let case = format!("{window:?}, searching {searching}, trial {trial}: {toasts:?} on {page:?}");
            for part in [toasts, last] {
                assert!(part[0] >= page[0] && part[0] + part[2] <= page[0] + page[2] + 0.5, "{case}");
                assert!(part[1] >= page[1] - 0.5 && part[1] + part[3] <= page[1] + page[3] + 0.5, "{case}");
            }
            // The latest can be closed.
            let close = rt.elements().into_iter().rfind(|e| e.path.ends_with("/toast-close")).unwrap().rect;
            let press_close = |rt: &mut Runtime<AppState>| {
                rt.pointer_down(close[0] + 5.0, close[1] + 5.0);
                rt.frame(1.0 / 60.0);
                rt.pointer_up(close[0] + 5.0, close[1] + 5.0);
                settle(rt);
            };
            // A search that is open over the page is closed first.
            if rt.elements().iter().any(|e| e.path.ends_with("/search-scrim")) {
                press_close(&mut rt);
                assert!(searching && !rt.state.search_open && rt.state.toasts.len() == 3, "{case}");
            }
            press_close(&mut rt);
            assert_eq!(rt.state.toasts.len(), 2, "{case}");
        }
    }
}

/// The word that atmosd is gone leaves the page more room than it takes, whatever the reason.
#[test]
fn a_lost_atmosd_leaves_room_for_the_page() {
    for window in SMALL {
        let mut s = machine(Hub::Home);
        text_size(&mut s, 20.0);
        s.metrics.lose(Some(&long_reason()));
        s.gone = Some((0.0, true));
        let mut rt = app(s, window);
        settle(&mut rt);
        let (page, alert, button) = (rect_of(&rt, "/page-area"), rect_of(&rt, "/gone"), rect_of(&rt, "/try-again"));
        assert!(page[3] > alert[3], "{window:?}: {alert:?} leaves {page:?}");
        assert!(button[0] + button[2] <= alert[0] + alert[2] && alert[0] + alert[2] <= window.0, "{window:?}");
        let about = rect_of(&rt, "/gone about");
        rt.pointer_move(about[0] + 5.0, about[1] + 5.0);
        settle(&mut rt);
        let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
        assert!(tip.is_some_and(|tip| tip.ends_with("changes fail.")), "{window:?}");
    }
}

/// Puts a change of the keyboard layout on trial.
fn on_trial(s: &mut AppState) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let trial = json!({"state": "ok", "at": 1, "rows": [{"name": "input.layout", "until": now + 20_000.0}]});
    s.metrics.put(Metric::AtmosTrials, serde_json::from_value(trial).unwrap());
}

/// A dialog that changes something starts from what is there, which typing replaces, and leaves it
/// alone when it wasn't changed: some changes ask for a password.
#[test]
fn a_change_starts_from_what_is_there() {
    let change = "list environment.variables OMARCHY_SCREENSHOT_DIR button 0";
    let variable = |value: &str| json!({"name": "OMARCHY_SCREENSHOT_DIR", "value": value});
    for (hub, button, had, sent) in [
        (Hub::System, "system.hostname button", "laptop", json!("desk")),
        (Hub::Accounts, "accounts.full_name button", "Some Body", json!("desk")),
        (Hub::Environment, change, "/home/user/Shots", variable("desk")),
    ] {
        let mut rt = app(machine(hub), (1040.0, 2400.0));
        press(&mut rt, button);
        assert_eq!(rt.state.typed("dialog-value"), had);
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "{button}: nothing was changed");

        press(&mut rt, button);
        write(&mut rt, "desk");
        assert_eq!(rt.state.typed("dialog-value"), "desk");
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(asked(&mut rt)["value"], sent, "{button}");
    }
    // Something new starts empty.
    let mut rt = app(machine(Hub::Environment), (1040.0, 2400.0));
    press(&mut rt, "environment.set button");
    assert!(rt.state.typed("dialog-name").is_empty() && rt.state.typed("dialog-value").is_empty());
}

/// What Ctrl+Z does can be pressed too, in the bar at the top, which says what it would take back.
#[test]
fn a_change_can_be_taken_back_with_the_mouse() {
    let has = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.key.as_deref() == Some(key));
    let label = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone()).unwrap_or_default()
    };
    let answer = |rt: &mut Runtime<AppState>, id: u32| {
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    for w in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Security), (w, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        assert!(!has(&rt, "take-back") && !has(&rt, "make-again"), "nothing was changed yet");
        let beside = |rt: &Runtime<AppState>| ["/live", "/favorite", "/breadcrumb"].map(|key| rect_of(rt, key));
        let was_beside = beside(&rt);
        let was = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap();
        rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
        answer(&mut rt, 1);
        asked(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Take back: Firewall");
        assert_eq!(label(&rt, "make-again"), "Make again");
        assert_eq!(beside(&rt), was_beside, "they moved");
        let place = rect_of(&rt, "/take-back");
        let [way, live] = [was_beside[2], was_beside[0]];
        assert!(place[0] > way[0] + way[2] && place[0] + 2.0 * place[2] <= live[0], "{place:?}");
        // Nothing is asked for by the one that has nothing to do.
        press(&mut rt, "make-again");
        assert!(rt.state.metrics.unsent.is_empty());

        // Also from a search, where the key would take back what was typed. In a narrow window that lies
        // over the page.
        if w > 1000.0 {
            rt.state.open_search();
        }
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt)["value"], json!(was));
        answer(&mut rt, 2);
        assert_eq!(rect_of(&rt, "/take-back"), place);
        assert_eq!(
            (label(&rt, "take-back"), label(&rt, "make-again")),
            ("Take back".into(), "Make again: Firewall".into())
        );
        press(&mut rt, "make-again");
        assert_eq!(asked(&mut rt)["value"], json!(!was));
        answer(&mut rt, 3);
        assert_eq!(label(&rt, "take-back"), "Take back: Firewall");

        // What is on trial has a way back of its own.
        on_trial(&mut rt.state);
        rt.invalidate();
        settle(&mut rt);
        assert!(!has(&rt, "take-back"));
    }
    // Of a list it says which row.
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    let call = atmos::metrics::Call::new(atmos::metrics::Action::HooksSet).with("path", "theme-set").with("on", false);
    rt.state.flip(&call, "Runs", "Theme set");
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(label(&rt, "take-back"), "Take back: Theme set");
}

/// The tip of the button goes when that has nothing left to do, and doesn't come back by itself.
#[test]
fn a_button_that_is_done_keeps_no_tip() {
    let mut rt = app(machine(Hub::Security), (1040.0, 900.0));
    let set = |rt: &mut Runtime<AppState>, metric: Metric, id: u32| {
        let on = rt.state.metrics.flag(metric).unwrap();
        rt.state.metrics.set(metric, Value::Flag(!on));
        rt.state.metrics.answer(1_000_000 + id, Ok(String::new()));
        rt.invalidate();
        settle(rt);
    };
    let tip = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    set(&mut rt, Metric::SecurityFirewall, 1);
    set(&mut rt, Metric::SecuritySshServer, 2);
    let (x, y) = rt.find("take-back").unwrap();
    rt.pointer_move(x, y);
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    assert!(tip(&rt, "Take back: SSH server"), "{:?}", texts(&rt));
    press(&mut rt, "take-back");
    rt.state.metrics.answer(1_000_003, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(tip(&rt, "Take back: Firewall"), "it doesn't say what is next");
    press(&mut rt, "take-back");
    rt.state.metrics.answer(1_000_004, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.tip, None);
    let (x, y) = rt.find("make-again").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    press(&mut rt, "make-again");
    assert!(!tip(&rt, "Take back: Firewall"));
}

/// Taking back a switch by its entry in the log is the same as flipping it: it can be made again, and what
/// was changed before can still be taken back.
#[test]
fn the_log_takes_back_switches_like_their_rows() {
    let label = |rt: &Runtime<AppState>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label.clone()).unwrap_or_default()
    };
    for (name, now, action, back, forth) in [
        ("hooks.set", "theme-set: On", "hooks.set", json!({"path": "theme-set", "on": false}), "Theme set"),
        ("agents.connect", "Agent: On", "agents.connect", json!({"id": "a", "on": false}), "Agent"),
    ] {
        let mut s = machine(Hub::Changes);
        let mut agents = s.metrics.get(Metric::AgentsInstalled).clone();
        agents.rows.truncate(1);
        for (of, value) in
            [("id", json!("a")), ("name", json!("Agent")), ("connected", json!(true)), ("can_connect", json!(true))]
        {
            agents.rows[0][of] = value;
        }
        s.metrics.put(Metric::AgentsInstalled, agents);
        let row = json!({"id": "1", "at": 1000, "name": name, "now": now});
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
        let firewall = s.metrics.flag(Metric::SecurityFirewall).unwrap();
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(!firewall));
        s.metrics.answer(1_000_001, Ok(String::new()));
        s.metrics.unsent.clear();
        let mut rt = app(s, (1040.0, 900.0));
        assert_eq!(label(&rt, "take-back"), "Take back: Firewall");
        press(&mut rt, "list atmos.changes 1 button 0");
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": action, "value": back}));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), format!("Take back: {forth}"));
        press(&mut rt, "take-back");
        asked(&mut rt);
        rt.state.metrics.answer(1_000_003, Ok(String::new()));
        rt.state.tell(1.0);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(label(&rt, "take-back"), "Take back: Firewall", "{name}: what was before it is gone");
        let toast = rt.state.toasts.last().unwrap();
        assert!(toast.hub != Hub::Changes && toast.text.ends_with(&format!("is on again for {forth}")), "{toast:?}");
    }
}

/// The choices of a control stand apart as far as they are from its edge, and the thumb is on the chosen one.
#[test]
fn choices_side_by_side_do_not_touch() {
    let mut rt = app(machine(Hub::Bar), (1040.0, 900.0));
    let of = |rt: &Runtime<AppState>, value: &str| rect_of(rt, &format!("/bar.position-{value}"));
    let (all, options) = (rect_of(&rt, "/bar.position-options"), rt.state.options(Metric::BarPosition));
    let names: Vec<_> = options.iter().map(|o| o.value.clone()).collect();
    let rects: Vec<_> = names.iter().map(|name| of(&rt, name)).collect();
    assert!(rects.len() > 1);
    assert_eq!(rects[0][0] - all[0], 2.0);
    for pair in rects.windows(2) {
        assert_eq!(pair[1][0] - pair[0][0] - pair[0][2], 2.0);
    }
    let last = rects.last().unwrap();
    assert_eq!(all[0] + all[2] - last[0] - last[2], 2.0);
    for (name, rect) in names.iter().zip(&rects) {
        rt.state.metrics.put(
            Metric::BarPosition,
            Reading { options: options.clone(), ..single(State::Ok, Value::Text(name.clone())) },
        );
        rt.invalidate();
        settle(&mut rt);
        let thumb = rt
            .elements()
            .iter()
            .find(|e| e.path.contains("/bar.position-options") && e.path.ends_with("/thumb"))
            .unwrap()
            .rect;
        assert!((thumb[0] - rect[0]).abs() < 0.6 && (thumb[2] - rect[2]).abs() < 0.6, "{name}: {thumb:?} and {rect:?}");
    }
}

/// With all that the bar at the top can have in it, there is room for it in the smallest window.
#[test]
fn the_bar_at_the_top_has_room() {
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        let on = s.metrics.flag(Metric::SecurityFirewall).unwrap();
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(!on));
        s.metrics.answer(1_000_001, Ok(String::new()));
        s.metrics.lose(Some("atmosd stopped"));
        s.gone = Some((-100.0, true));
        let rt = app(s, (560.0, 700.0));
        assert!(texts(&rt).contains(&"Not connected".into()));
        let (path, tools) = (rect_of(&rt, "/active-hub-label"), rect_of(&rt, "/take-back"));
        assert!(path[0] + path[2] + 16.0 <= tools[0], "{hub:?}: {path:?} and {tools:?}");
    }
}

/// What the bar at the top has on several pages is in the same place on all of them.
#[test]
fn the_bar_at_the_top_stays_as_pages_change() {
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Home);
        s.metrics.set(Metric::SecurityFirewall, Value::Flag(false));
        s.metrics.answer(1_000_001, Ok(String::new()));
        let mut rt = app(s, (width, 700.0));
        let mut places = std::collections::BTreeMap::new();
        for &hub in Hub::ALL {
            rt.state.open(hub);
            rt.invalidate();
            settle(&mut rt);
            for e in rt.elements().iter().filter(|e| ["/live", "/favorite"].iter().any(|key| e.path.ends_with(key))) {
                let was = *places.entry(e.path.clone()).or_insert(e.rect);
                assert_eq!(e.rect, was, "{hub:?} moves {}", e.path);
            }
        }
        assert_eq!(places.len(), 2, "{places:?}");
    }
}

/// Adding, changing and removing a variable can be taken back, and leaves what was changed before.
#[test]
fn a_variable_is_taken_back() {
    let mut s = machine(Hub::Environment);
    let own = json!({"state": "ok", "at": 1, "rows": [
        {"name": "EDITOR", "value": "vim", "mine": true},
        {"name": "PAGER", "value": "less", "mine": false},
    ]});
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(own).unwrap());
    let set = |name: &str, value: &str| ("environment.set".to_string(), json!({"name": name, "value": value}));
    let remove = |name: &str| ("environment.remove".to_string(), json!({"name": name}));
    let asked = |rt: &mut Runtime<AppState>| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        assert_eq!(all.len(), 1, "{all:?}");
        (all[0]["key"].as_str().unwrap().to_string(), all[0]["value"].clone())
    };
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let mut id = 1_000_000;
    let mut goes = |rt: &mut Runtime<AppState>| {
        id += 1;
        rt.state.metrics.answer(id, Ok("Programs that you open from now on have it.".into()));
        rt.invalidate();
        settle(rt);
    };
    let has = |rt: &Runtime<AppState>, said: &str| texts(rt).iter().any(|t| t == said);
    // Something else, which can still be taken back in the end.
    let firewall = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap_or_default();
    rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!firewall));
    asked(&mut rt);
    goes(&mut rt);

    press(&mut rt, "list environment.variables EDITOR button 1");
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), remove("EDITOR"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), set("EDITOR", "vim"));
    goes(&mut rt);
    assert!(has(&rt, "EDITOR is “vim” again"), "{:?}", texts(&rt));
    press(&mut rt, "make-again");
    assert_eq!(asked(&mut rt), remove("EDITOR"));
    goes(&mut rt);
    press(&mut rt, "take-back");
    asked(&mut rt);
    goes(&mut rt);

    press(&mut rt, "list environment.variables EDITOR button 0");
    write(&mut rt, "nano");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), set("EDITOR", "nano"));
    goes(&mut rt);
    settle(&mut rt);
    press(&mut rt, "take-back");
    assert_eq!(asked(&mut rt), set("EDITOR", "vim"));
    goes(&mut rt);

    // A new one, and one that covers what isn't theirs.
    for name in ["FOO", "PAGER"] {
        press(&mut rt, "environment.set button");
        write(&mut rt, name);
        key(&mut rt, Key::Tab);
        write(&mut rt, "most");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt), set(name, "most"));
        goes(&mut rt);
        settle(&mut rt);
        press(&mut rt, "take-back");
        assert_eq!(asked(&mut rt), remove(name));
        goes(&mut rt);
    }
    let left = rt.elements().iter().find(|e| e.key.as_deref() == Some("take-back")).and_then(|e| e.label.clone());
    assert_eq!(left.as_deref(), Some("Take back: Firewall"));
}

/// Closing the prompt for the password calls a change off. That is no failure to tell of: a switch goes
/// back, a dialog keeps what was typed, and taking a change back is still to be done.
#[test]
fn what_is_called_off_did_not_fail() {
    let called_off = |rt: &mut Runtime<AppState>, id: u32| {
        rt.state.metrics.dismissed(1_000_000 + id);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let undo = |rt: &mut Runtime<AppState>| {
        rt.state.metrics.unsent.clear();
        let mods = Mods { ctrl: true, cmd: true, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
        rt.state.metrics.unsent.len()
    };
    // A switch.
    let mut rt = app(machine(Hub::Security), (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    let was = rt.state.metrics.flag(Metric::SecurityFirewall).unwrap();
    let before = texts(&rt);
    rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.metrics.flag(Metric::SecurityFirewall), Some(!was));
    called_off(&mut rt, 1);
    assert_eq!(rt.state.metrics.flag(Metric::SecurityFirewall), Some(was));
    assert_eq!(texts(&rt), before);
    assert_eq!(undo(&mut rt), 0, "there is nothing to take back");

    // Taking one back, from another page.
    rt.state.metrics.set(Metric::SecurityFirewall, Value::Flag(!was));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.open(Hub::Sound);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(undo(&mut rt), 1);
    called_off(&mut rt, 3);
    assert!(rt.state.toasts.is_empty(), "{:?}", rt.state.toasts);
    assert_eq!(undo(&mut rt), 1, "it can't be tried again");

    // A dialog.
    let mut rt = app(machine(Hub::Accounts), (1040.0, 1200.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "accounts.full_name button");
    write(&mut rt, "desk");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    asked(&mut rt);
    called_off(&mut rt, 1);
    assert_eq!(rt.state.typed("dialog-value"), "desk");
    assert!(rt.state.overlay.is_some(), "what was typed is lost");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!("desk"), "it can't be sent again");
}

/// A press beside a dialog closes it only when nothing is lost by that. Escape always does.
#[test]
fn a_press_outside_loses_nothing() {
    let outside = |rt: &mut Runtime<AppState>| {
        rt.pointer_down(20.0, 700.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(20.0, 700.0);
        settle(rt);
        rt.state.overlay.is_none()
    };
    let escape = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Escape);
        settle(rt);
        rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty()
    };
    let open = |hub, button: &str| {
        let mut rt = app(machine(hub), (1040.0, 720.0));
        press(&mut rt, button);
        assert!(rt.state.overlay.is_some(), "{button}");
        rt
    };
    // A form as it was opened, empty or with what is there.
    for (hub, button) in [(Hub::Network, "network.wifi_join button"), (Hub::System, "system.hostname button")] {
        assert!(outside(&mut open(hub, button)), "{button}");
        let mut rt = open(hub, button);
        write(&mut rt, "x");
        assert!(!outside(&mut rt), "{button}: what was typed is lost");
        assert_eq!(rt.state.fields.values().filter(|edit| edit.text == "x").count(), 1);
        assert!(escape(&mut rt), "{button}");
    }
    // A question.
    let mut rt = open(Hub::Profiles, "list profiles.saved Night button 2");
    assert!(!outside(&mut rt) && escape(&mut rt));
    // A menu.
    let mut rt = open(Hub::Sound, "audio.output-trigger");
    assert!(outside(&mut rt));
}

/// Why a dialog was refused stays until something else is typed, and the field that was typed in
/// keeps the keyboard.
#[test]
fn a_refusal_goes_once_it_is_corrected() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2400.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "network.wifi_join button");
    write(&mut rt, "Hidden");
    key(&mut rt, Key::Tab);
    write(&mut rt, "wrong");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    // While it is under way, nothing can be typed that would be lost with the dialog.
    let read_only = |rt: &Runtime<AppState>| {
        let all = spoken(rt);
        let field = all.iter().find(|(node, _)| node["key"] == "dialog-password").unwrap();
        field.0["states"].to_string().contains("read-only")
    };
    assert!(read_only(&rt));
    write(&mut rt, "er");
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("Hidden", "wrong"));
    asked(&mut rt);
    rt.state.metrics.fail("network.wifi_join Hidden", "the password was not accepted".into());
    rt.invalidate();
    settle(&mut rt);
    let says = |rt: &Runtime<AppState>| texts(rt).contains(&"The password was not accepted".into());
    let typed_in = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
    assert!(says(&rt));
    let (why, field) = (rect_of(&rt, "/problem"), rect_of(&rt, "/dialog-password-field"));
    assert!(why[1] > field[1] && why[1] < field[1] + field[3], "{why:?} is not at {field:?}");
    assert_eq!(typed_in(&rt).as_deref(), Some("dialog-password"));
    assert!(!read_only(&rt) && rt.state.sent.is_empty());
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(!says(&rt), "it still says what was wrong with something else");
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("Hidden", "wron"));
}

/// The buttons of a dialog are there however much it has to say, and why it was refused is in view.
#[test]
fn a_dialog_fits_a_small_window() {
    use atmos::state::{Dialog, Field, Step, Target};
    for window in SMALL {
        for fields in 1..=2 {
            let mut s = machine(Hub::System);
            text_size(&mut s, 20.0);
            s.ask(Dialog {
                title: "Add a variable to the environment of every program".into(),
                body: "What is running already doesn't see it until it is started again.".into(),
                fields: [Field::new("name", "Name"), Field::new("value", "Value")][..fields].to_vec(),
                button: "Add".into(),
                danger: false,
                target: Target::Set(Metric::SystemHostname),
                step: Step::Sent("system.hostname".into()),
            });
            s.metrics.fail("system.hostname", long_reason());
            let mut rt = app(s, window);
            rt.poll = Some(atmos::live::poll);
            rt.invalidate();
            settle(&mut rt);
            let case = format!("{window:?} with {fields} fields");
            let inside =
                |[_, y, _, h]: [f32; 4], [_, top, _, tall]: [f32; 4]| y >= top - 0.5 && y + h <= top + tall + 0.5;
            let (dialog, body) = (rect_of(&rt, "/dialog"), rect_of(&rt, "/dialog/body"));
            assert!(inside(dialog, [0.0, 0.0, 0.0, window.1]), "{case}: {dialog:?}");
            assert!(inside(rect_of(&rt, "/dialog-accept"), dialog), "{case}: the buttons are outside");
            let why = rect_of(&rt, "/problem");
            assert!(why[1] + why[3] <= body[1] + body[3] + 0.5, "{case}: {why:?} is below {body:?}");
            // All of it can be read with the keyboard, from a field and from a button.
            for tabs in [0, fields + 1] {
                for _ in 0..tabs {
                    key(&mut rt, Key::Tab);
                }
                settle(&mut rt);
                for (way, part) in [(Key::PageUp, "/dialog/body/title"), (Key::PageDown, "/problem")] {
                    for _ in 0..12 {
                        key(&mut rt, way.clone());
                        settle(&mut rt);
                    }
                    let (at, body) = (rect_of(&rt, part), rect_of(&rt, "/dialog/body"));
                    let shown = if way == Key::PageUp {
                        at[1] >= body[1] - 0.5
                    } else {
                        at[1] + at[3] <= body[1] + body[3] + 0.5
                    };
                    assert!(shown, "{case}, {tabs} tabs, {way:?}: {at:?} in {body:?}");
                }
            }
        }
    }
}

/// The bar that asks whether to keep a change leaves the page its room, though undoing it failed
/// for a reason that goes on and on. Pointing at that tells the rest.
#[test]
fn a_failed_trial_leaves_room_for_the_page() {
    for window in SMALL {
        for searching in [false, true] {
            let mut s = machine(Hub::Home);
            text_size(&mut s, 20.0);
            if searching {
                s.open_search();
            }
            on_trial(&mut s);
            s.metrics.fail("trial input.layout", long_reason());
            let mut rt = app(s, window);
            settle(&mut rt);
            let (page, bar) = (rect_of(&rt, "/page-area"), rect_of(&rt, "/trial-input.layout"));
            assert!(page[3] > bar[3], "{window:?}, searching {searching}: {bar:?} leaves {page:?}");
            let why = rect_of(&rt, "/trial input.layout failed");
            rt.pointer_move(why[0] + 5.0, why[1] + 5.0);
            settle(&mut rt);
            let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
            assert!(tip.is_some_and(|tip| tip.ends_with("left on device")), "{window:?}");
        }
    }
}

/// The window draws for as long as anything moves, and levels move with every reading. So they do
/// it quickly, and not for a step that nobody sees.
#[test]
fn levels_come_to_rest_soon() {
    let mut s = machine(Hub::Monitor);
    // Charts that are being read pulse.
    for chart in atmos::pages::charts(Hub::Monitor, s.span) {
        s.metrics.put_history(chart.metric, Err("none".into()));
    }
    let mut rt = app(s, (1040.0, 720.0));
    settle(&mut rt);
    let mut frames = |metric: Metric, values: Vec<(String, f64)>| {
        rt.state.metrics.put(metric, reading(State::Ok, values));
        rt.invalidate();
        (0..60).take_while(|_| rt.frame(1.0 / 60.0)).count()
    };
    let threads = |by: f64| (0..32).map(|i| (i.to_string(), 5.0 + by * f64::from(i % 2))).collect();
    frames(Metric::CpuThreadUsage, threads(0.0));
    frames(Metric::MemoryUsage, vec![(String::new(), 25.0)]);
    let moved = frames(Metric::CpuThreadUsage, threads(40.0));
    assert!((4..=20).contains(&moved), "the bars take {moved} frames");
    let moved = frames(Metric::MemoryUsage, vec![(String::new(), 60.0)]);
    assert!((4..=20).contains(&moved), "the meters take {moved} frames");
    assert_eq!(frames(Metric::MemoryUsage, vec![(String::new(), 60.1)]), 0, "for a tenth of a percent");
}

/// What a screen reader is given: every node with whether changes to it are announced, which goes
/// for all that is inside an announced one, too.
fn spoken(rt: &Runtime<AppState>) -> Vec<(Json, bool)> {
    fn gather(node: &Json, live: bool, all: &mut Vec<(Json, bool)>) {
        let states = node["states"].as_array().into_iter().flatten().filter_map(Json::as_str);
        let live = live || states.into_iter().any(|state| state.starts_with("live-"));
        all.push((node.clone(), live));
        for child in node["children"].as_array().into_iter().flatten() {
            gather(child, live, all);
        }
    }
    let mut all = Vec::new();
    gather(&rt.accessibility_json(), false, &mut all);
    all
}

/// The names that are announced.
fn announced(rt: &Runtime<AppState>) -> Vec<String> {
    let live = spoken(rt).into_iter().filter(|(_, live)| *live);
    live.filter_map(|(node, _)| Some(node["name"].as_str()?.to_string())).filter(|name| !name.is_empty()).collect()
}

/// Each part of an announcement with a name is announced by itself, so one is a single part.
#[test]
fn an_announcement_is_told_once() {
    let mut rt = app(machine(Hub::Network), (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    press(&mut rt, "network.speed_test button");
    press(&mut rt, "nav-sound");
    rt.state.metrics.answer(1_000_001, Err("no connection".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), ["Speed test: No connection"]);
    let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    for button in ["Show: Speed test", "Close: Speed test"] {
        assert!(names.iter().any(|name| name == button), "{button}");
    }

    let mut rt = app(machine(Hub::Sound), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.lose(Some("run `just build` and see"));
    rt.invalidate();
    (0..240).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let told = announced(&rt);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("Not connected. ") && told[0].contains("is gone: run just build and see. Until"));
    press(&mut rt, "try-again");
    assert!(texts(&rt).contains(&"Trying…".into()));
    assert_eq!(announced(&rt), told, "it is told again as its button changes");
}

/// The focus goes from control to control, past the hints and errors written beside them.
#[test]
fn a_control_says_its_hint_and_how_its_change_went() {
    let node = |rt: &Runtime<AppState>, key: &str| {
        spoken(rt).into_iter().map(|(node, _)| node).find(|n| n["key"] == key).unwrap_or_else(|| panic!("no {key}"))
    };
    let about = |rt: &Runtime<AppState>, key: &str| node(rt, key)["description"].as_str().unwrap_or("").to_string();

    let rt = app(machine(Hub::Network), (1040.0, 6000.0));
    assert_eq!(about(&rt, "network.speed_test button"), "Downloads and uploads for a few seconds.");
    assert_eq!(about(&rt, "network.dns-trigger"), "Who turns names into addresses. Asks for your password.");
    assert_eq!(about(&rt, "list network.wifi_networks Cafe button 0"), "Weak · Open to anyone");
    assert_eq!(about(&rt, "open-security"), Hub::Security.description());
    let rt = app(machine(Hub::Appearance), (1040.0, 6000.0));
    assert_eq!(about(&rt, "appearance.text_size-slider"), "In the bar, menus, and this window.");
    assert_eq!(about(&rt, "swatches"), "For apps built with GTK. This window follows the theme.");

    // A switch is its whole row, whose words would be read a second time.
    let mut rt = app(machine(Hub::Workspaces), (1040.0, 6000.0));
    let hint = "Move to the next workspace with three fingers.";
    assert_eq!(about(&rt, "workspaces.swipe"), hint);
    let inside = node(&rt, "workspaces.swipe")["children"].to_string().replace('\u{a0}', " ");
    assert!(!inside.contains(hint) && !inside.contains("Swipe on"), "{inside}");

    // It is announced as it fails. The switch, which has the focus, would be read out as well if
    // its description changed with that.
    rt.poll = Some(atmos::live::poll);
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "workspaces.swipe");
    rt.state.metrics.answer(1_000_001, Err("Hyprland refused it".into()));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(announced(&rt), ["Hyprland refused it"]);
    assert_eq!(about(&rt, "workspaces.swipe"), hint);
    // Whoever comes back to it is told.
    key(&mut rt, Key::Tab);
    assert_eq!(about(&rt, "workspaces.swipe"), hint, "it changes in the moment the focus leaves");
    (0..30).for_each(|_| _ = rt.frame(1.0 / 60.0));
    assert_eq!(about(&rt, "workspaces.swipe"), "Hyprland refused it");

    // What a dialog asks about is read as it opens.
    let mut rt = app(machine(Hub::Network), (1040.0, 6000.0));
    press(&mut rt, "list network.wifi_networks Home: attic button 1");
    let body = rt.elements().into_iter().find(|e| e.path.ends_with("/body/text")).and_then(|e| e.text).unwrap();
    assert_eq!(about(&rt, "dialog"), body.replace('\u{a0}', " "));
}

/// The sidebar is one list of pages in named groups, folded or not, and says which page is open.
#[test]
fn the_sidebar_says_what_it_is() {
    for width in [560.0, 1040.0] {
        let rt = app(machine(Hub::Sound), (width, 2000.0));
        let all = spoken(&rt);
        let list = all.iter().map(|(node, _)| node).find(|n| n["key"] == "nav").unwrap();
        assert_eq!((list["role"].as_str(), list["name"].as_str()), (Some("tab-list"), Some("Pages")));
        let groups = list["children"].as_array().unwrap();
        let names: Vec<_> = groups.iter().filter_map(|group| group["name"].as_str()).collect();
        assert_eq!(names, ["Overview", "Look", "Input", "Device", "Apps", "Admin"]);
        let tabs: Vec<_> = groups.iter().flat_map(|group| group["children"].as_array().unwrap()).collect();
        assert_eq!(tabs.len(), Hub::ALL.len(), "there is more in it than pages");
        for tab in tabs {
            let open = tab["states"].as_array().into_iter().flatten().any(|state| state == "selected");
            assert_eq!(open, tab["key"] == "nav-sound", "{tab}");
        }
    }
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

/// Two processes of one program are two things to end.
#[test]
fn controls_of_things_with_one_title_are_told_apart() {
    let process = |pid: &str, name: &str| json!({"pid": pid, "name": name, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": 1, "app": "", "icon": ""});
    let mut s = machine(Hub::Monitor);
    let rows = [process("7", "firefox"), process("8", "firefox"), process("9", "waybar")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table).unwrap());
    let rt = app(s, (1040.0, 6000.0));
    let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    for name in ["End: firefox, process 7", "End: firefox, process 8", "Force quit: firefox, process 8", "End: waybar"]
    {
        assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{name}");
    }
}

/// A setting that does nothing as others are says so, and can't be moved until it does something.
#[test]
fn a_setting_without_effect_waits() {
    let flag = |s: &mut AppState, metric, on| s.metrics.put(metric, single(State::Ok, Value::Flag(on)));
    let side = |s: &mut AppState, at: &str| {
        let was = s.metrics.get(Metric::BarPosition).clone();
        s.metrics.put(Metric::BarPosition, Reading { values: [(String::new(), Value::Text(at.into()))].into(), ..was });
    };
    type Turn = Box<dyn Fn(&mut AppState, bool)>;
    let cases: [(Hub, Metric, Turn); 4] = [
        (Hub::Idle, Metric::IdleScreensaver, Box::new(move |s, on| flag(s, Metric::IdleScreensaverEnabled, on))),
        (Hub::Windows, Metric::WindowsBlurSize, Box::new(move |s, on| flag(s, Metric::WindowsBlur, on))),
        (Hub::Bar, Metric::BarHeight, Box::new(move |s, on| side(s, if on { "top" } else { "left" }))),
        (Hub::Bar, Metric::BarWidth, Box::new(move |s, on| side(s, if on { "right" } else { "bottom" }))),
    ];
    for (hub, metric, turn) in cases {
        let mut rt = app(machine(hub), (1040.0, 2000.0));
        let slider = format!("{}-slider", metric.name());
        let mut heights = Vec::new();
        for on in [false, true] {
            turn(&mut rt.state, on);
            rt.invalidate();
            settle(&mut rt);
            let all = rt.elements();
            let element = all.iter().find(|e| e.path.ends_with(&slider)).unwrap();
            assert_eq!(element.focusable, on, "{metric:?}");
            let row = all.iter().find(|e| e.key.as_deref() == Some(metric.name())).unwrap();
            heights.push(row.rect[3]);
            let [x, y, w, h] = element.rect;
            rt.pointer_down(x + w - 2.0, y + h / 2.0);
            rt.frame(1.0 / 60.0);
            rt.pointer_up(x + w - 2.0, y + h / 2.0);
            settle(&mut rt);
            assert_eq!(rt.state.metrics.unsent.is_empty(), !on, "{metric:?}, on {on}");
        }
        assert_eq!(heights[0], heights[1], "{metric:?} changes its height");
    }
}

/// The pickers of a list are below each other, though only some rows have a switch.
#[test]
fn the_pickers_of_workspaces_line_up() {
    for width in [560.0, 1040.0] {
        let rt = app(machine(Hub::Workspaces), (width, 2000.0));
        let all = rt.elements();
        let ends = |what: &str| {
            let of = all
                .iter()
                .filter(|e| e.key.as_deref().is_some_and(|k| k.contains("workspaces.rules") && k.ends_with(what)));
            of.map(|e| e.rect[0] + e.rect[2]).collect::<Vec<_>>()
        };
        let pickers = ends("-trigger");
        assert!(pickers.len() >= 10 && !ends(" switch").is_empty(), "{pickers:?}");
        assert!(pickers.iter().all(|end| (end - pickers[0]).abs() < 0.5), "{pickers:?}");
    }
}

/// The control of a setting stays the same when what the machine offers for it changes.
#[test]
fn a_choice_keeps_its_control() {
    use atmos::metrics::{Kind, Offered};
    for (hub, metric) in [
        (Hub::Sound, Metric::AudioOutput),
        (Hub::Sound, Metric::AudioInput),
        (Hub::System, Metric::SystemTimezone),
        (Hub::Network, Metric::NetworkDns),
        (Hub::Appearance, Metric::AppearanceFont),
    ] {
        assert!(metric.kind() == Kind::Choice && metric.options().is_none(), "{metric:?}");
        for count in [1, 2, 4, 5, 20] {
            let mut s = machine(hub);
            let options = (0..count).map(|i| Offered::new(format!("o{i}"), format!("One {i}"))).collect();
            s.metrics.put(metric, Reading { options, ..single(State::Ok, Value::Text("o0".into())) });
            let rt = app(s, (1040.0, 2400.0));
            let menu = rt.elements().iter().any(|e| e.key.as_deref() == Some(&format!("{}-trigger", metric.name())));
            assert!(menu, "{metric:?} with {count} options is no menu");
        }
    }
    // Options that are always the same are all in view.
    let rt = app(machine(Hub::Bar), (1040.0, 2400.0));
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("bar.position-options")));
}

/// How far back the charts go is chosen on the line of their title, at every size.
#[test]
fn the_span_is_beside_its_title() {
    for (width, size) in [(1040.0, 12.0), (560.0, 12.0), (560.0, 16.0)] {
        let mut s = machine(Hub::Monitor);
        text_size(&mut s, size);
        let rt = app(s, (width, 2400.0));
        let all = rt.elements();
        let title = all.iter().find(|e| e.text.as_deref() == Some("Over time")).unwrap().rect;
        let span = all.iter().find(|e| e.key.as_deref() == Some("span-options")).unwrap().rect;
        assert!(
            (title[1] + title[3] / 2.0 - span[1] - span[3] / 2.0).abs() < 1.0,
            "{width}, {size}: {title:?} {span:?}"
        );
        assert!(title[0] + title[2] < span[0] && span[0] + span[2] <= width, "{width}, {size}: {title:?} {span:?}");
    }
}

/// The caption of the processor is whole at every width, as it leaves out what there is no room for.
#[test]
fn the_load_is_told_whole() {
    let mut long = 0;
    for size in [12.0, 16.0] {
        for width in [560.0, 640.0, 700.0, 760.0, 840.0, 900.0, 1040.0] {
            let mut s = machine(Hub::Home);
            text_size(&mut s, size);
            let rt = app(s, (width, 900.0));
            let all = rt.elements();
            let caption = all.iter().find(|e| e.text.as_deref().is_some_and(|t| t.starts_with("Load "))).unwrap();
            let words = caption.text.as_deref().unwrap();
            let needs = rune::text::advance(words, atmos::theme::type_::CAPTION) * size as f32 / 12.0;
            assert!(needs <= caption.rect[2] + 1.0, "{width}, {size}: {words} takes {needs} of {}", caption.rect[2]);
            long += usize::from(words.contains("threads"));
        }
    }
    assert!((4..12).contains(&long), "{long} of 14 are long");
}

/// Whatever can be pressed shows that it is pointed at, and that it is held down. Only what is
/// chosen already doesn't, as pressing it does nothing.
#[test]
fn controls_answer_the_pointer() {
    let away = (1039.0, 2399.0);
    let look = |rt: &Runtime<AppState>, path: &str| {
        let of = rt.elements().into_iter().filter(|e| e.path.starts_with(path));
        of.map(|e| (e.fill, e.text_color, e.hover, e.press, e.scale)).collect::<Vec<_>>()
    };
    let wait = |rt: &mut Runtime<AppState>| (0..8).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let mut roles = std::collections::BTreeSet::new();
    for hub in [Hub::Home, Hub::Bar, Hub::Capture, Hub::Workspaces, Hub::Bluetooth] {
        let mut rt = app(machine(hub), (1040.0, 2400.0));
        let all = rt.elements();
        let chosen = all.iter().filter(|e| e.key.as_deref() == Some("thumb")).map(|e| e.rect[0]).collect::<Vec<_>>();
        let controls =
            all.iter().filter(|e| e.focusable && matches!(e.role, "button" | "radio" | "switch" | "combobox"));
        for e in controls.filter(|e| e.role != "radio" || !chosen.contains(&e.rect[0])) {
            let (x, y) = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
            rt.pointer_move(away.0, away.1);
            wait(&mut rt);
            let rest = look(&rt, &e.path);
            rt.pointer_move(x, y);
            wait(&mut rt);
            let over = look(&rt, &e.path);
            rt.pointer_down(x, y);
            wait(&mut rt);
            let held = look(&rt, &e.path);
            rt.pointer_move(away.0, away.1);
            rt.pointer_up(away.0, away.1);
            assert!(rest != over, "{hub:?}: {} doesn't show that it is pointed at", e.path);
            assert!(over != held, "{hub:?}: {} doesn't show that it is held", e.path);
            roles.insert(e.role);
        }
    }
    assert_eq!(roles.len(), 4, "{roles:?}");
}

/// What can be pressed in a row doesn't look like what the row tells.
#[test]
fn buttons_dont_look_like_values() {
    for (hub, value, button) in
        [(Hub::Profiles, "In use", "Remove"), (Hub::Network, "Connected", "Leave"), (Hub::Services, "Running", "Stop")]
    {
        let rt = app(machine(hub), (1040.0, 2400.0));
        let all = rt.elements();
        let color = |words: &str| {
            let of = all.iter().find(|e| e.text.as_deref() == Some(words) && e.path.contains("/control/"));
            of.unwrap_or_else(|| panic!("{hub:?}: no {words}")).text_color.unwrap()
        };
        assert_ne!(color(value), color(button), "{hub:?}");
    }
}

/// Where a description wraps, its last line has more than a word.
#[test]
fn no_word_is_left_alone() {
    use atmos::ui::kit::together;
    assert_eq!(together("Lower keeps programs in memory."), "Lower keeps programs in\u{a0}memory.");
    assert_eq!(together("Save screenshots in"), "Save screenshots\u{a0}in");
    for same in [
        "",
        "One",
        "Two words",
        "Now three words",
        "Not in /home/user/a/long/folder",
        "It is in /home/user/a/long/folder now",
    ] {
        assert_eq!(together(same), same);
    }
    // Where it would be left alone, the line above gives it another.
    type Words = (String, f32);
    fn view(s: &Words, _: &mut rune::Cx<Words>) -> rune::El {
        let words = rune::text(s.0.clone()).key("words").font(atmos::theme::type_::HINT).wrap();
        rune::col().child(rune::row().w(s.1).child(words.grow(1.0).min_w(0.0)))
    }
    let height = |words: &str, width: f32| {
        let mut rt = Runtime::new((words.to_string(), width), view, (1000.0, 400.0), Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.elements().into_iter().find(|e| e.path.ends_with("words")).unwrap().rect[3]
    };
    // Nor in the name of a setting.
    for (hub, name) in [(Hub::Capture, "Save screenshots\u{a0}in"), (Hub::Idle, "Dim the screen\u{a0}after")] {
        let rt = app(machine(hub), (480.0, 2000.0));
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some(name)), "{name}");
    }
    let words = "How much of memory may wait for the disk before writing begins.";
    for width in [200.0, 260.0, 320.0, 340.0] {
        let (before, after) = (height(words, width), height(&together(words), width));
        assert!(before > 20.0 && before == after, "{width}: {before} high, then {after}");
    }
}

/// The numbers at the top of a page say less in a narrow window, but no caption is cut off.
#[test]
fn the_captions_of_the_vitals_are_whole() {
    let captions = |hub, width| {
        let rt = app(machine(hub), (width, 1000.0));
        ["vital-cpu", "vital-memory", "vital-third"].map(|tile| {
            let all = rt.elements();
            let caption = all.iter().find(|e| e.path.ends_with(&format!("{tile} caption"))).unwrap();
            let words = caption.text.clone().unwrap();
            let needs = rune::text::advance(&words, atmos::theme::type_::CAPTION);
            assert!(caption.rect[2] >= needs - 0.5, "{words:?} is {} wide of {needs}", caption.rect[2]);
            words
        })
    };
    for hub in [Hub::Home, Hub::Monitor] {
        assert_eq!(captions(hub, 1040.0), ["Load 1.50, 2 cores, 4 threads", "3.8 GB of 15.3 GB", "2 h left"]);
        for width in [480.0, 620.0, 760.0, 800.0] {
            captions(hub, width);
        }
        assert_eq!(captions(hub, 480.0), ["Load 1.50", "of 15.3 GB", "2 h left"]);
    }
}

/// However narrow the window, values end where the switches and buttons of other rows do, and how
/// full a disk is can be read beside its bar.
#[test]
fn values_stay_in_their_rows() {
    for &hub in Hub::ALL {
        for width in [480.0, 560.0, 640.0] {
            let rt = app(machine(hub), (width, 3000.0));
            let all = rt.elements();
            for row in all.iter().filter_map(|e| e.path.strip_suffix("/labels")) {
                let [x, _, w, _] = all.iter().find(|e| e.path == row).unwrap().rect;
                let within =
                    |e: &&rune::ElementInfo| e.path.starts_with(&format!("{row}/")) && e.path.ends_with("/value-box");
                for value in all.iter().filter(within) {
                    let end = value.rect[0] + value.rect[2];
                    assert!(
                        end <= x + w - atmos::ui::kit::ROW_PAD + 0.5,
                        "{hub:?} at {width}: {} ends at {end} of {}",
                        value.path,
                        x + w
                    );
                }
            }
        }
    }

    let disk = json!({"path": "/", "device": "/dev/mapper/root", "kind": "btrfs", "used": 442.7e9, "free": 556.4e9, "size": 999.1e9});
    for (width, bar) in [(480.0, None), (560.0, Some(80.0)), (1040.0, Some(120.0))] {
        let mut s = machine(Hub::Disks);
        let mut now = serde_json::to_value(&s.metrics.get(Metric::DisksMounted).rows).unwrap();
        now[0].as_object_mut().unwrap().extend(disk.as_object().unwrap().clone());
        let rows = json!({"state": "ok", "at": 1, "rows": now});
        s.metrics.put(Metric::DisksMounted, serde_json::from_value(rows).unwrap());
        let rt = app(s, (width, 1000.0));
        let all = rt.elements();
        let value = all.iter().find(|e| e.text.as_deref().is_some_and(|t| t.ends_with("GB free"))).unwrap();
        let needs = rune::text::advance(value.text.as_deref().unwrap(), atmos::theme::type_::VALUE);
        assert!(value.rect[2] >= needs - 0.5, "{:?} has {} of {needs} at {width}", value.text, value.rect[2]);
        // The bar gives way, and goes when there would be next to nothing of it.
        let drawn = all.iter().find(|e| e.path.ends_with("/level-box")).map(|e| e.rect[2]);
        assert!(drawn.is_some() == bar.is_some() && drawn >= bar, "{drawn:?} at {width}");
    }
}

/// In a narrow window a short name takes no more than it needs, so that the value beside it is whole.
/// A long one keeps its share.
#[test]
fn a_short_name_leaves_room_for_its_value() {
    let rt = app(machine(Hub::Services), (480.0, 1000.0));
    let wide = app(machine(Hub::Services), (1040.0, 1000.0));
    for end in ["usr-ok.service value", "usr-ok.service label"] {
        assert!((rect_of(&rt, end)[2] - rect_of(&wide, end)[2]).abs() < 1.0, "{end} is cut off");
    }

    let hint = rune::text::advance("Fine", atmos::theme::type_::HINT);
    assert!(rect_of(&rt, "usr-ok.service hint")[2] >= hint);

    let long = json!({"name": "a-service-with-a-rather-long-name.service", "about": "", "state": "running",
        "running": true, "failed": false, "at_start": true, "can_enable": true});
    let mut s = machine(Hub::Services);
    let rows = json!({"state": "ok", "at": 1, "rows": [long]});
    s.metrics.put(Metric::ServicesUser, serde_json::from_value(rows).unwrap());
    let rt = app(s, (480.0, 1000.0));
    let labels = rect_of(&rt, "a-service-with-a-rather-long-name.service/labels");
    assert!((labels[2] - 120.0).abs() < 1.0, "{labels:?}");
}

/// A row that leads to another page says all of what is there, however narrow the window.
#[test]
fn a_link_is_told_whole() {
    for (window, size) in [((560.0, 1600.0), 12.0), ((560.0, 1600.0), 20.0), ((1040.0, 1600.0), 12.0)] {
        for (hub, to) in [(Hub::Security, Hub::Sentinel), (Hub::Disks, Hub::Monitor)] {
            let mut s = machine(hub);
            text_size(&mut s, size);
            let rt = app(s, window);
            let row = rect_of(&rt, &format!("/open-{}", to.slug()));
            let all = rt.elements();
            let hint = all.iter().find(|e| e.path.ends_with(&format!("/open-{}/labels/hint", to.slug()))).unwrap();
            assert_eq!(hint.text.clone().map(|text| text.replace('\u{a0}', " ")).as_deref(), Some(to.description()));
            let case = format!("{hub:?} at {window:?}, {size}: {:?} in {row:?}", hint.rect);
            assert!(hint.rect[1] >= row[1] && hint.rect[1] + hint.rect[3] <= row[1] + row[3] - 4.0, "{case}");
            // One line where there is room for it.
            assert_eq!(hint.rect[3] < 20.0, window.0 > 1000.0 || hub == Hub::Disks, "{case}");
        }
    }
}

/// The sidebar shows which page is open: at the start, after a search, and when it folds.
#[test]
fn the_open_page_is_in_view_in_the_sidebar() {
    let hub = Hub::Security;
    let seen = |rt: &mut Runtime<AppState>, when: &str| {
        settle(rt);
        settle(rt);
        let all = rt.elements();
        let of = |end: &str| all.iter().find(|e| e.path.ends_with(end) && !e.exiting).unwrap().rect;
        let (list, item) = (of("/nav-scroll"), of("/nav-security"));
        // Clear of the fade at its edges, too.
        let (from, to) = (list[1] + 12.0, list[1] + list[3] - 12.0);
        assert!(item[1] >= from && item[1] + item[3] <= to, "{when}: {item:?} in {list:?}");
    };
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(hub), (width, 500.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        seen(&mut rt, &format!("{width}: at the start"));
        key(&mut rt, Key::Text("/".into()));
        settle(&mut rt);
        write(&mut rt, "volume");
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        assert!(!rt.state.searching());
        seen(&mut rt, &format!("{width}: after a search"));
        rt.set_viewport((1600.0 - width, 500.0), 1.0);
        seen(&mut rt, &format!("{width}: folded or not"));
    }
}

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

/// Without the row beside it, a name must say which of several things a control is for.
#[test]
fn no_two_controls_of_a_page_have_one_name() {
    for &hub in Hub::ALL {
        let mut names = std::collections::HashSet::new();
        for (node, _) in spoken(&app(machine(hub), (1040.0, 6000.0))) {
            if !node["actions"].as_array().is_some_and(|all| all.iter().any(|action| action == "focus")) {
                continue;
            }
            let name = node["name"].as_str().unwrap_or("");
            assert!(!name.is_empty(), "{hub:?}: {} has no name", node["key"]);
            assert!(names.insert((node["role"].to_string(), name.to_string())), "{hub:?}: {name} twice");
        }
    }
}

/// The frames drawn until nothing moves.
fn frames(rt: &mut Runtime<AppState>) -> usize {
    (0..120).take_while(|_| rt.frame(1.0 / 60.0)).count()
}

/// Whoever walks through the pages with the keys sees one at a time, at once.
#[test]
fn pages_change_at_once() {
    let mut rt = app(machine(Hub::Displays), (1040.0, 720.0));
    rt.on_key = Some(atmos::ui::on_key);
    let seen = |rt: &Runtime<AppState>| -> Vec<(String, f32)> {
        let all = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("page-scroll-")));
        all.filter(|e| e.opacity > 0.0).map(|e| (e.key.unwrap(), e.opacity)).collect()
    };
    for (i, hub) in ["windows", "workspaces", "bar"].into_iter().enumerate() {
        if i == 2 {
            let (x, y) = rt.find("nav-bar").unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        } else {
            rt.key(KeyEvent { key: Key::Command('j'), mods: Mods { ctrl: true, ..Mods::default() } });
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(seen(&rt), [(format!("page-scroll-{hub}"), 1.0)]);
        if i < 2 {
            let more = frames(&mut rt);
            assert!(more <= 2, "{hub} moves for {more} frames");
        }
        settle(&mut rt);
    }
}

/// The page makes room for the word that atmosd is gone, and is never seen through it.
#[test]
fn a_lost_atmosd_pushes_the_page_without_covering_it() {
    for reduced in [false, true] {
        let mut s = machine(Hub::Input);
        s.metrics.put(
            Metric::AccessibilityReduceMotion,
            serde_json::from_value(json!({"state": "ok", "at": 1, "values": {"": reduced}})).unwrap(),
        );
        let mut rt = app(s, (1040.0, 720.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let top = rect_of(&rt, "/page-area")[1];
        let mut took = Vec::new();
        for lost in [true, false] {
            rt.state.metrics.lose(lost.then_some("atmosd stopped"));
            rt.state.gone = lost.then_some((0.0, true)).or(rt.state.gone);
            rt.invalidate();
            let mut last = rect_of(&rt, "/page-area")[1];
            let mut moved = 0;
            for frame in 1..=60 {
                rt.frame(1.0 / 60.0);
                let page = rect_of(&rt, "/page-area")[1];
                if (page - last).abs() > 0.5 {
                    moved = frame;
                }
                last = page;
                let alert = rt.elements().into_iter().find(|e| e.path.ends_with("/gone") && e.visible[3] > 0.0);
                let below = alert.map_or(0.0, |e| e.visible[1] + e.visible[3]);
                assert!(below <= page + 1.0, "frame {frame}: it reaches {below}, the page starts at {page}");
            }
            assert_eq!(last > top + 40.0, lost);
            took.push(moved);
        }
        if reduced {
            assert!(took.iter().all(|&n| n <= 2), "{took:?} frames with reduced motion");
        } else {
            assert!(took[1] < took[0] && took[0] <= 30, "{took:?} frames to come and to go");
        }
    }
}

/// So does the bar about a change on trial, from below. It ends with the window.
#[test]
fn a_trial_pushes_the_page_without_covering_anything() {
    let mut rt = app(machine(Hub::Input), (1040.0, 720.0));
    settle(&mut rt);
    let end = |rt: &Runtime<AppState>| rect_of(rt, "/page-area")[1] + rect_of(rt, "/page-area")[3];
    let all = end(&rt);
    for asks in [true, false] {
        if asks {
            on_trial(&mut rt.state);
        } else {
            rt.state.metrics.put(Metric::AtmosTrials, Reading { rows: Vec::new(), ..reading(State::Ok, []) });
        }
        rt.invalidate();
        for frame in 1..=60 {
            rt.frame(1.0 / 60.0);
            let bar = rt.elements().into_iter().find(|e| e.path.ends_with("/trial-input.layout") && e.visible[3] > 0.0);
            let Some([_, top, _, height]) = bar.map(|e| e.visible) else { continue };
            assert!(top >= end(&rt) - 1.0, "frame {frame}: it starts at {top}, the page ends at {}", end(&rt));
            let below = 720.0;
            assert!(top + height <= below + 1.0, "frame {frame}: it reaches {}, past {below}", top + height);
        }
        assert_eq!(end(&rt) < all - 40.0, asks);
    }
}

/// A held key would leave a gliding knob behind.
#[test]
fn a_slider_is_where_the_key_took_it() {
    let mut rt = app(machine(Hub::Input), (1040.0, 900.0));
    let knob = |rt: &Runtime<AppState>| rect_of(rt, "input.sensitivity-slider/knob")[0];
    let slider = "input.sensitivity-slider";
    let (x, y) = rt.find(slider).unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    for way in [Key::Right, Key::Home, Key::End] {
        let before = knob(&rt);
        rt.key(KeyEvent { key: way, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        let now = knob(&rt);
        settle(&mut rt);
        assert!(knob(&rt) != before && (now - knob(&rt)).abs() < 0.1, "at {now}, on the way to {}", knob(&rt));
    }
}

/// What the pointer only passes doesn't draw the page again: not as it moves, and not as a list
/// scrolls under it. Where it comes to rest, a tooltip still tells the whole of a text cut off.
#[test]
fn passing_over_rows_draws_nothing_again() {
    thread_local!(static VIEWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    fn counted(s: &AppState, cx: &mut rune::Cx<AppState>) -> rune::El {
        VIEWS.set(VIEWS.get() + 1);
        view(s, cx)
    }
    let mut s = machine(Hub::Software);
    let long = "What it is for, at a length that no row has room for. ".repeat(4);
    let row =
        |i: usize| json!({"name": format!("package-{i}"), "version": "1", "about": long, "size": 1, "source": "a"});
    let rows: Vec<Json> = (0..200).map(row).collect();
    let reading = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(reading).unwrap());
    let mut rt = Runtime::new(s, counted, (1040.0, 720.0), Env::new(true, 1.0));
    settle(&mut rt);

    let first = rt.elements().into_iter().find(|e| e.path.ends_with("package-3 hint")).unwrap().rect;
    let (x, y) = (first[0] + 20.0, first[1] + 5.0);
    // The page notes which of its sections the pointer comes to.
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    let before = VIEWS.get();
    for i in 0..40 {
        rt.pointer_move(x, y + 1.4 * i as f32);
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(VIEWS.get(), before, "the pointer moved");

    // Rows come into reach now and then. That is all.
    rt.pointer_move(x, 400.0);
    for _ in 0..20 {
        rt.wheel(x, 400.0, -30.0);
        rt.frame(1.0 / 60.0);
    }
    let drawn = VIEWS.get() - before;
    assert!(drawn <= 4, "drawn {drawn} times in 20 frames of scrolling");

    settle(&mut rt);
    let hint = rt.elements().into_iter().find(|e| e.path.ends_with(" hint") && e.rect[1] > 300.0).unwrap().rect;
    rt.pointer_move(x, hint[1] + 5.0);
    settle(&mut rt);
    let tip = rt.elements().into_iter().find(|e| e.path.contains("/tip/")).and_then(|e| e.text);
    assert_eq!(tip.as_deref().map(str::trim), Some(long.trim()));
}

/// The window as `machine` leaves it for the next start, with nothing read yet.
fn unread(hub: Hub, prefs: atmos::prefs::Prefs) -> AppState {
    let mut s = AppState { active_hub: hub, prefs, ..AppState::default() };
    text_size(&mut s, 12.0);
    s
}

/// What is being read has the room it will need: as its readings come, nothing on a page moves or
/// changes its height. A list that was never read can't know its length. All else can.
#[test]
fn nothing_moves_as_the_readings_come() {
    /// Of what is on the page, as deep as the rows of its cards: where it starts and how high it is.
    fn places(rt: &Runtime<AppState>, hub: Hub) -> std::collections::BTreeMap<String, (f32, f32)> {
        let on_page = format!("/hub-{}/", hub.slug());
        let elements = rt.elements().into_iter();
        let places = elements.filter_map(|e| {
            let (_, path) = e.path.split_once(&on_page)?;
            // The preview shows the settings themselves, and the lines are between the rows.
            let row = path.split('/').count() <= 4 && !path.contains("/screen/") && !path.contains("/sep-");
            row.then(|| (path.to_string(), (e.rect[1], e.rect[3])))
        });
        places.collect()
    }

    let mut moved = Vec::new();
    for width in [1040.0, 560.0] {
        for &hub in Hub::ALL {
            let mut rt = app(machine(hub), (width, 12000.0));
            rt.poll = Some(atmos::live::poll);
            rt.invalidate();
            settle(&mut rt);
            let read = places(&rt, hub);
            let known = places(&app(unread(hub, rt.state.prefs.clone()), (width, 12000.0)), hub);
            let first = places(&app(unread(hub, AppState::default().prefs), (width, 12000.0)), hub);
            for (path, (top, height)) in &read {
                if let Some((at, high)) = known.get(path)
                    && (at - top).abs().max((high - height).abs()) > 1.0
                {
                    moved.push(format!("{width} {}: {path} at {at}, {high} high, then {top}, {height}", hub.slug()));
                }
                // The rows of cards, but not those that lists bring along.
                if let Some((_, high)) =
                    first.get(path).filter(|_| path.contains("/card-") && path.split('/').count() == 4)
                    && (high - height).abs() > 1.0
                {
                    moved.push(format!("{width} {}: {path} was {high} high, then {height}", hub.slug()));
                }
            }
        }
    }
    assert!(moved.is_empty(), "{}", moved.join("\n"));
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

/// Programs change places with every reading, but not while the pointer is on them: another one
/// would be under it just as a button is pressed.
#[test]
fn rows_stay_in_place_under_the_pointer() {
    let reading = |at: u64, busy: &[(&str, f64)]| {
        let row = |(name, cpu): &(&str, f64)| json!({"pid": *name, "name": *name, "user": "me", "cpu": *cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = busy.iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": rows})).unwrap()
    };
    let order = |rt: &Runtime<AppState>, names: &[&str]| {
        let mut all: Vec<_> = names.iter().map(|n| (rect_of(rt, &format!("{n} label"))[1], n.to_string())).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    let read = |rt: &mut Runtime<AppState>, table| {
        rt.state.metrics.put(Metric::SystemProcesses, table);
        rt.invalidate();
        settle(rt);
    };
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::SystemProcesses, reading(1, &[("one", 9.0), ("two", 5.0), ("three", 1.0)]));
    let mut rt = app(s, (1040.0, 6000.0));
    assert_eq!(order(&rt, &["one", "two", "three"]), ["one", "two", "three"]);

    let [x, y, w, h] = rect_of(&rt, "two label");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    read(&mut rt, reading(2, &[("new", 30.0), ("three", 20.0), ("two", 5.0), ("one", 1.0)]));
    assert_eq!(order(&rt, &["one", "two", "three", "new"]), ["one", "two", "three", "new"]);
    // One that has ended is gone all the same.
    read(&mut rt, reading(3, &[("three", 20.0), ("two", 5.0)]));
    assert_eq!(order(&rt, &["two", "three"]), ["two", "three"]);

    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert_eq!(order(&rt, &["two", "three"]), ["three", "two"]);
}

/// Nor do they leave the keyboard: a program that calms down would drop out of the first 20 with
/// the focus on its button, and Tab would begin at the top again.
#[test]
fn rows_stay_in_place_under_the_keyboard() {
    let reading = |calm: usize| {
        let mut rows: Vec<_> = (10..50).map(|i| (i, if i == calm { 0.0 } else { 90.0 - i as f64 })).collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1));
        let row = |(i, cpu)| json!({"pid": format!("p{i}"), "name": format!("prog{i}"), "user": "me", "cpu": cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = rows.into_iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    let focus = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).map(|e| e.path.clone());
    let has =
        |rt: &Runtime<AppState>, row: &str| rt.elements().iter().any(|e| e.path.ends_with(&format!(" {row} label")));
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::SystemProcesses, reading(49));
    let mut rt = app(s, (1040.0, 6000.0));
    rt.on_key = Some(atmos::ui::on_key);
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(rt);
    };
    let on = |rt: &Runtime<AppState>, row: &str| focus(rt).is_some_and(|path| path.contains(&format!(" {row} button")));
    for _ in 0..80 {
        tab(&mut rt);
        if on(&rt, "p12") {
            break;
        }
    }
    assert!(on(&rt, "p12"), "{:?}", focus(&rt));
    rt.state.metrics.put(Metric::SystemProcesses, reading(12));
    rt.state.hold_rows();
    rt.invalidate();
    settle(&mut rt);
    assert!(on(&rt, "p12"), "{:?}", focus(&rt));
    tab(&mut rt);
    tab(&mut rt);
    assert!(on(&rt, "p13"), "{:?}", focus(&rt));

    // The pointer takes over, and the list is in order again.
    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert!(!has(&rt, "p12") && has(&rt, "p13"));
}

/// The pointer may be there before the rows are, and new ones come and go while it is.
#[test]
fn rows_that_come_under_the_pointer_stay_there() {
    let mut s = machine(Hub::Monitor);
    let reading = |names: &[&str]| {
        let row = |name: &&str| json!({"pid": *name, "name": *name, "user": "me", "cpu": 1.0, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = names.iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    let list = atmos::pages::of(Hub::Monitor).iter().find(|section| section.title == "Busiest programs");
    s.over = list;
    assert!(s.over.is_some());
    let mut read = |names: &[&str]| {
        s.metrics.put(Metric::SystemProcesses, reading(names));
        s.hold_rows();
        s.steady["list system.processes"].join(" ")
    };
    assert_eq!(read(&[]), "");
    assert_eq!(read(&["a", "b"]), "a b");
    assert_eq!(read(&["c", "b", "a"]), "a b c");
    assert_eq!(read(&["d", "c", "a"]), "a c d");
}

/// The scale of a chart is as high as its plot, with its lines where the labels are, and all of it
/// can be read.
#[test]
fn a_chart_has_its_scale_beside_it() {
    const MB: f64 = 1024.0 * 1024.0;
    let cases = [
        (Metric::CpuUsage, 30.0, ["100%", "50%", "0"]),
        (Metric::NetworkReceived, 880.0 * MB, ["1 GB/s", "512 MB/s", "0"]),
        (Metric::NetworkReceived, 0.0, ["1 MB/s", "512 KB/s", "0"]),
    ];
    for (metric, peak, want) in cases {
        let mut s = machine(Hub::Monitor);
        let points = [0, 1, 2].map(|i| [f64::from(i) * 300_000.0, 0.0, 0.0, peak]).to_vec();
        let points = [(String::new(), points)].into();
        s.metrics.put_history(metric, Ok(History { from: 0, to: 86_400_000, step_ms: 300_000, points }));
        let rt = app(s, (480.0, 6000.0));
        let all = rt.elements();
        let of = format!("/chart {} card/", metric.name());
        let find = |end: &str| all.iter().find(|e| e.path.contains(&of) && e.path.ends_with(end)).unwrap();
        let plot = find(&format!("/chart {}", metric.name())).rect;
        let labels = ["scale/top", "scale/middle", "scale/zero"].map(find);
        assert_eq!(labels.map(|e| e.text.clone().unwrap()), want);
        for label in labels {
            let needs = rune::text::advance(label.text.as_deref().unwrap(), atmos::theme::type_::CAPTION);
            assert!(
                label.rect[2] >= needs - 0.5 && label.rect[0] + needs < plot[0],
                "{:?} in {:?}",
                label.text,
                label.rect
            );
        }
        let grid = ["grid-1", "grid-0.5", "grid-0"].map(|line| find(line).rect[1] - plot[1]);
        assert!(grid[0] < 2.0 && (grid[1] - plot[3] / 2.0).abs() < 1.0 && grid[2] > plot[3] - 2.0, "{grid:?}");
    }
}

/// A port that others can reach is only a warning when no firewall is in the way, and says why.
#[test]
fn an_open_port_warns_without_a_firewall() {
    let ports = |on: Option<bool>| {
        let mut s = machine(Hub::Sentinel);
        let row = |id: &str, address: &str, open| json!({"id": id, "protocol": "TCP", "port": 22, "address": address, "program": id, "app": "", "open": open});
        let rows = [row("sshd", "Everywhere", true), row("local", "This machine only", false)];
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::NetworkListening, serde_json::from_value(table).unwrap());
        let firewall = on.map_or(reading(State::Unavailable, std::iter::empty::<(String, f64)>()), |on| {
            single(State::Ok, Value::Flag(on))
        });
        s.metrics.put(Metric::SecurityFirewall, firewall);
        let section = atmos::pages::of(Hub::Sentinel).iter().find(|s| s.title == "Listening for connections").unwrap();
        let entries = section.items[0].reorders().unwrap().entries(&s);
        entries.iter().map(|e| (e.detail.clone(), e.value.clone(), e.alert)).collect::<Vec<_>>()
    };
    let row = |detail: &str, alert| (detail.to_string(), "Port 22".to_string(), alert);
    let local = row("This machine only · TCP", false);
    assert_eq!(ports(Some(true)), [row("Open to the network · TCP", false), local.clone()]);
    assert_eq!(ports(None), [row("Open to the network · TCP", false), local.clone()]);
    assert_eq!(ports(Some(false)), [row("Open to the network, and the firewall is off · TCP", true), local]);
}

/// Where it says that a restart is needed it can be done, but not by a slip of the hand.
#[test]
fn a_needed_restart_is_one_press_and_an_answer_away() {
    let narrow = app(machine(Hub::System), (480.0, 2000.0));
    let all = narrow.elements();
    let why = all.iter().find(|e| e.text.as_deref() == Some("Kernel updated")).unwrap();
    assert!(why.rect[2] >= rune::text::advance("Kernel updated", atmos::theme::type_::VALUE) - 0.5, "{:?}", why.rect);

    let mut s = machine(Hub::System);
    let mut rt = app(s, (1040.0, 2000.0));
    let has = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.ends_with("/power.restart button"));
    assert!(has(&rt));
    press(&mut rt, "power.restart button");
    settle(&mut rt);
    match &rt.state.overlay {
        Some(Overlay::Dialog(dialog)) => {
            assert_eq!((dialog.title.as_str(), dialog.button.as_str()), ("Restart now?", "Restart"));
            assert!(dialog.danger && dialog.body.contains("saved"), "{}", dialog.body);
        }
        other => panic!("{other:?}"),
    }
    assert!(rt.state.metrics.work("power.restart").is_none(), "it asks first");

    s = machine(Hub::System);
    s.metrics.put(Metric::SystemRestartNeeded, single(State::Ok, Value::Text("No".into())));
    assert!(!has(&app(s, (1040.0, 2000.0))));
}

/// That nothing is wrong looks like good news, but only if it is known, and only where it is some.
#[test]
fn good_news_has_a_check() {
    let marked = |hub, metric: Metric, state: &str| {
        let mut s = machine(hub);
        let now = json!({"state": state, "at": 1, "rows": [], "reason": if state == "ok" { None } else { Some("no answer") }});
        s.metrics.put(metric, serde_json::from_value(now).unwrap());
        let row = format!("/list {}/check", metric.name());
        app(s, (1040.0, 3000.0)).elements().iter().any(|e| e.path.ends_with(&row))
    };
    for hub in [Hub::Sentinel, Hub::Diagnostics] {
        assert!(marked(hub, Metric::DiagnosticsProblems, "ok"), "{hub:?}");
        assert!(!marked(hub, Metric::DiagnosticsProblems, "failed"), "{hub:?}");
        assert!(!marked(hub, Metric::DiagnosticsProblems, "stale"), "{hub:?}");
    }
    assert!(marked(Hub::Software, Metric::SoftwareUpdates, "ok"));
    assert!(!marked(Hub::Software, Metric::SoftwarePackages, "ok"));
}

/// A switch beside "Running" would seem to stop a service, so what it does is said before the first.
#[test]
fn the_switches_of_services_are_explained_first() {
    for width in [480.0, 1040.0] {
        let rt = app(machine(Hub::Services), (width, 3000.0));
        let all = rt.elements();
        let top = |section: usize, end: &str| {
            let of = format!("/section-{section}/");
            let tops = all.iter().filter(|e| e.path.contains(&of) && e.path.ends_with(end)).map(|e| e.rect[1]);
            tops.fold(f32::MAX, f32::min)
        };
        for section in [0, 1] {
            let (note, switch) = (top(section, "/note"), top(section, ".service switch"));
            assert!(note < switch && switch < f32::MAX, "{section} at {width}: {note}, {switch}");
        }
    }
}

/// The load is written alike on Home and on Monitor, and is as wide with every reading.
#[test]
fn the_load_is_written_alike() {
    for (load, said) in [(1.5, "1.50"), (2.0, "2.00"), (0.126, "0.13")] {
        for hub in [Hub::Home, Hub::Monitor] {
            let mut s = machine(hub);
            s.metrics.put(Metric::SystemLoad, single(State::Ok, Value::Number(load)));
            let rt = app(s, (1040.0, 4000.0));
            let there = texts(&rt).iter().any(|t| t.split([' ', ',']).any(|word| word == said));
            assert!(there, "{said} on {}: {:?}", hub.slug(), texts(&rt));
        }
    }
}

/// A script of Omarchy is told by when it runs, in words.
#[test]
fn a_hook_says_when_it_runs() {
    let hook = |name: &str, event: &str| json!({"path": format!("{event}.d/{name}"), "name": name, "event": event, "on": true});
    let rows = [hook("setup-agent.hook", "post-update"), hook("10-sync.sh", "theme-set"), hook("show", "my-app-start")];
    let mut s = machine(Hub::Hooks);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::HooksScripts, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 1200.0)));
    for said in [
        "Setup agent",
        "After an update of Omarchy",
        "Sync",
        "When the theme changes",
        "Show",
        "When “my-app-start” happens",
    ] {
        assert!(all.iter().any(|t| t == said), "{said}: {all:?}");
    }
}

/// Rows that lead to another page line up with those of the lists above them.
#[test]
fn links_line_up_with_lists() {
    let rt = app(machine(Hub::Diagnostics), (1040.0, 2400.0));
    let all = rt.elements();
    let first = |row: &str, end: &str| {
        let found = all.iter().find(|e| e.path.contains(row) && e.path.ends_with(end));
        found.unwrap_or_else(|| panic!("no {end} in {row}")).rect
    };
    let (listed, link) = ("list diagnostics.problems", "open-system");
    let (theirs, ours) = (first(listed, "/icon"), first(link, "/badge"));
    assert_eq!((theirs[0], theirs[2], theirs[3]), (ours[0], ours[2], ours[3]));
    assert_eq!(first(listed, "/labels")[0], first(link, "/labels")[0]);
    assert_eq!(first(listed, "disk sda")[3], first(link, link)[3]);
}

/// The versions in a list are all set in the letters of the page, also one that could be an address.
#[test]
fn versions_in_a_list_look_alike() {
    let versions = ["5.1", "7.3.10", "7.1.2.36", "1.0rc2", "r2921+644251f25"];
    let rows: Vec<Json> = versions
        .iter()
        .map(|v| json!({"name": format!("p{v}"), "version": format!("{v}-1"), "about": "", "size": 1, "source": ""}))
        .collect();
    let mut s = machine(Hub::Software);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let rt = app(s, (1040.0, 1200.0));
    for version in versions {
        let all = rt.elements();
        let shown = all.iter().find(|e| e.text.as_deref() == Some(version)).unwrap_or_else(|| panic!("no {version}"));
        let width = rune::text::advance(version, atmos::theme::type_::HINT);
        assert!((shown.rect[2] - width).abs() < 1.5, "{version} is {} wide, not {width}", shown.rect[2]);
    }
}

/// An agent that Atmos can't connect has no switch, and says what to do instead.
#[test]
fn an_agent_without_a_switch_says_what_to_do() {
    let mut rt = app(machine(Hub::Agentic), (480.0, 1200.0));
    rt.poll = Some(atmos::live::poll);
    let all = rt.elements();
    let switches: Vec<_> = all.iter().filter(|e| e.path.ends_with(" switch")).map(|e| e.path.as_str()).collect();
    assert!(switches.iter().any(|path| path.contains("pi")), "{switches:?}");
    assert!(!switches.iter().any(|path| path.contains("opencode")), "{switches:?}");
    let says = "Add atmos mcp to its MCP servers yourself.";
    assert!(texts(&rt).iter().any(|t| t == says), "{:?}", texts(&rt));
    // The command is in a box, as in the note below, and is read out as it was written.
    let line = rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| plain(t) == says)).unwrap();
    assert_ne!(line.text.as_deref(), Some(says), "it has no room for a box");
    assert!(rt.accessibility_json().to_string().contains(says));
    // The command is a press away, with a space that a terminal knows.
    let copy = "list agents.installed opencode button 0";
    let place = rect_of(&rt, &format!("/{copy}"));
    let (x, y) = rt.find(copy).unwrap();
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    (0..10).for_each(|_| _ = rt.frame(1.0 / 60.0));
    let taken = rt.copy_request.take().map(|copy| copy.content().text().to_string());
    assert_eq!(taken.as_deref(), Some("atmos mcp"));
    assert!(texts(&rt).contains(&"Copied".into()) && rt.state.metrics.unsent.is_empty());
    for _ in 0..180 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rect_of(&rt, &format!("/{copy}")), place);
}

/// Displays have the names of the page Displays in the menus of Workspaces, too.
#[test]
fn a_display_has_one_name() {
    let shown = |titles: [&str; 2]| {
        let mut s = machine(Hub::Workspaces);
        let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
        let mut second = both.rows[0].clone();
        both.rows[0]["title"] = json!(titles[0]);
        second["name"] = json!("DP-1");
        second["title"] = json!(titles[1]);
        both.rows.push(second);
        s.metrics.put(Metric::DisplaysConnected, both);
        let mut rt = app(s, (1040.0, 1400.0));
        // The fourth is the one that has a display.
        press(&mut rt, "list workspaces.rules 4 Display-trigger");
        settle(&mut rt);
        texts(&rt)
    };
    let two = shown(["Built-in display", "Dell U2723QE"]);
    assert!(["Built-in display", "Dell U2723QE"].iter().all(|name| two.iter().any(|t| t == name)), "{two:?}");
    let alike = shown(["Dell U2723QE", "Dell U2723QE"]);
    assert!(
        ["Dell U2723QE (eDP-1)", "Dell U2723QE (DP-1)"].iter().all(|name| alike.iter().any(|t| t == name)),
        "{alike:?}"
    );
}

/// What has no known size says nothing about it, and not that it is empty.
#[test]
fn a_package_without_a_size_has_none() {
    let mut s = machine(Hub::Software);
    let row = |name: &str, size: f64| json!({"name": name, "version": "2.0", "about": "", "size": size, "source": ""});
    let table = json!({"state": "ok", "at": 1, "rows": [row("known", 1024.0), row("unknown", 0.0)]});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 1200.0)));
    let after = |name: &str| all.iter().skip_while(|t| *t != name).skip(1).take(3).collect::<Vec<_>>();
    assert_eq!(after("known"), ["2.0", "1.0 KB", "Remove"]);
    assert_eq!(after("unknown")[..2], ["2.0", "Remove"]);
}

/// Of what a machine with containers has, only what says something is listed, with its own first.
#[test]
fn connections_are_the_ones_that_matter() {
    let row = |name: &str, kind: &str, state: &str, address: &str| json!({"name": name, "kind": kind, "state": state, "connection": name, "address": address, "hardware": "00"});
    let rows = [
        row("br-18b85740fde2", "Bridge", "connected", "172.18.0.1/16"),
        row("enp1s0", "Ethernet", "connected", "192.0.2.7/24"),
        row("eth0", "Ethernet", "unavailable", ""),
        row("veth93ef7c4", "Ethernet", "unmanaged", ""),
        row("wlan0", "Wi-Fi", "unavailable", ""),
    ];
    let mut s = machine(Hub::Network);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::NetworkInterfaces, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 4000.0)));
    let at = |said: &str| all.iter().position(|t| t == said).unwrap_or_else(|| panic!("{said}: {all:?}"));
    assert!(at("Ethernet · enp1s0") < at("Docker network · br-18b85740fde2"));
    let _ = (at("No cable"), at("Off"));
    assert!(!all.iter().any(|t| t.contains("veth") || t.contains("Unmanaged")), "{all:?}");
}

/// What others can reach comes first, and one port is there once for every reach.
#[test]
fn open_ports_are_listed_by_reach() {
    let row = |protocol: &str, port: u32, address: &str, program: &str| {
        let id = format!("{protocol} {port} {address}");
        let open = address != "This machine only";
        json!({"id": id, "protocol": protocol, "port": port, "address": address, "program": program, "app": "", "open": open})
    };
    let rows = [
        row("TCP", 53, "This machine only", ""),
        row("UDP", 53, "This machine only", ""),
        row("UDP", 53, "172.17.0.1", ""),
        row("TCP", 3000, "This machine only", "node"),
        row("TCP", 9999, "Everywhere", ""),
        row("TCP", 22, "Everywhere", ""),
    ];
    let mut s = machine(Hub::Sentinel);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::NetworkListening, serde_json::from_value(table).unwrap());
    let all = texts(&app(s, (1040.0, 4000.0)));
    let from = all.iter().position(|t| t == "Listening for connections").unwrap();
    let said: Vec<_> = all[from + 1..from + 16].iter().map(String::as_str).collect();
    let want = [
        ["A system program", "Open to the network · TCP", "Port 9999"],
        ["A system program, usually SSH", "Open to the network · TCP", "Port 22"],
        ["A system program, usually DNS", "172.17.0.1 · UDP", "Port 53"],
        ["A system program, usually DNS", "This machine only · TCP and UDP", "Port 53"],
        ["node", "This machine only · TCP", "Port 3000"],
    ];
    assert_eq!(said, want.concat());
}

/// Keys have the names that people know, and are found by them.
#[test]
fn keys_have_the_names_on_them() {
    let rows = [
        json!({"id": "a", "keys": "Alt + AudioRaiseVolume", "does": "Louder", "also": ""}),
        json!({"id": "b", "keys": "Alt_R", "does": "Dictate", "also": ""}),
    ];
    let mut s = machine(Hub::Keybindings);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::KeysShortcuts, serde_json::from_value(table).unwrap());
    let items = atmos::pages::of(Hub::Keybindings).iter().flat_map(|section| section.items);
    let found: Vec<_> = items.filter_map(|item| item.reorders()).map(|list| list.entries(&s)).collect();
    let by = |query: &str| found.iter().flat_map(|list| list.iter()).filter(|entry| entry.matches(query)).count();
    assert_eq!((by("volume up"), by("right alt")), (1, 1));
    let all = texts(&app(s, (1040.0, 2000.0)));
    assert!(["Volume up", "Right Alt"].iter().all(|key| all.iter().any(|t| t == key)), "{all:?}");
}

/// What stands still is said in words. A zero could be a sensor that doesn't work.
#[test]
fn a_fan_that_rests_says_so() {
    let mut s = machine(Hub::Monitor);
    let fans = [("Rear".to_string(), 0.0), ("Front".to_string(), 900.0)];
    s.metrics.put(Metric::SensorsFans, reading(State::Ok, fans));
    let all = texts(&app(s, (1040.0, 5000.0)));
    let after = |name: &str| all[all.iter().rposition(|t| t == name).unwrap() + 1..][..2].to_vec();
    assert_eq!(after("Rear"), ["Fan", "Not turning"]);
    assert_eq!(after("Front"), ["Fan", "900 RPM"]);
}

/// With Wi-Fi or Bluetooth off, what needs it says so and can't be pressed.
#[test]
fn what_needs_a_radio_waits_for_it() {
    let scans = [
        (Hub::Network, Metric::NetworkWifi, Metric::NetworkWifiNetworks, "network.wifi_scan button", "Wi-Fi"),
        (Hub::Bluetooth, Metric::BluetoothPowered, Metric::BluetoothNearby, "bluetooth.scan button", "Bluetooth"),
    ];
    for (hub, radio, table, scan, name) in scans {
        let shown = |on: bool| {
            let mut s = machine(hub);
            s.metrics.put(radio, single(State::Ok, Value::Flag(on)));
            let none = json!({"state": "ok", "at": 1, "rows": []});
            s.metrics.put(table, serde_json::from_value(none).unwrap());
            app(s, (1040.0, 2000.0))
        };
        let (off, first) = (format!("{name} is off"), format!("Turn on {name} first."));
        let ready =
            |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.path.ends_with(scan)).unwrap().focusable;

        let mut rt = shown(true);
        assert!(ready(&rt) && !texts(&rt).iter().any(|t| *t == off || *t == first), "{hub:?}");
        press(&mut rt, scan);
        assert!(asked(&mut rt).is_object());

        let mut rt = shown(false);
        assert!(!ready(&rt) && [&off, &first].iter().all(|say| texts(&rt).contains(say)), "{hub:?}");
        press(&mut rt, scan);
        assert!(rt.state.metrics.unsent.is_empty(), "{hub:?} asked for it");
    }
}

/// A time that comes after another has ended the wait says that it is of no use.
#[test]
fn a_time_that_comes_too_late_says_so() {
    let said = |dim: f64, screensaver: f64, lock: f64, suspend: f64, on: bool| {
        let mut s = machine(Hub::Idle);
        let times = [
            (Metric::IdleDim, dim),
            (Metric::IdleScreensaver, screensaver),
            (Metric::IdleLock, lock),
            (Metric::IdleSuspend, suspend),
        ];
        for (metric, v) in times {
            s.metrics.put(metric, single(State::Ok, Value::Number(v)));
        }
        s.metrics.put(Metric::IdleScreensaverEnabled, single(State::Ok, Value::Flag(on)));
        let all = texts(&app(s, (1040.0, 1200.0)));
        all.into_iter().filter(|t| t.starts_with("Never ")).collect::<Vec<_>>()
    };
    assert!(said(60.0, 150.0, 300.0, 1800.0, true).is_empty());
    assert_eq!(said(0.0, 600.0, 300.0, 0.0, true), ["Never shows, as the screen locks before."]);
    assert_eq!(
        said(900.0, 600.0, 0.0, 300.0, true),
        ["Never dims, as the machine suspends before.", "Never shows, as the machine suspends before."]
    );
    // At the same time, or never, is no trouble, and a screensaver that is off has more to say.
    assert!(said(0.0, 300.0, 300.0, 0.0, true).is_empty());
    assert!(said(0.0, 0.0, 300.0, 60.0, true).is_empty());
    assert!(said(0.0, 600.0, 300.0, 0.0, false).is_empty());
}

/// A machine without a touchpad has one line about it. While that isn't sure, the settings are there.
#[test]
fn a_machine_without_a_touchpad_says_so_once() {
    let said = |devices: serde_json::Value| {
        let mut s = machine(Hub::Input);
        s.metrics.put(Metric::InputDevices, serde_json::from_value(devices).unwrap());
        let rt = app(s, (1040.0, 2000.0));
        let tap = texts(&rt).iter().any(|t| t == "Tap to click");
        (tap, texts(&rt).into_iter().filter(|t| t == "No touchpad.").count())
    };
    let row = |kind: &str| json!({"id": "a", "name": "A", "kind": kind});
    let listed = |kinds: &[&str]| json!({"state": "ok", "at": 1, "rows": kinds.iter().map(|kind| row(kind)).collect::<Vec<_>>()});
    assert_eq!(said(listed(&["Mouse", "Touchpad"])), (true, 0));
    assert_eq!(said(listed(&["Mouse", "Keyboard"])), (false, 1));
    assert_eq!(said(json!({"state": "failed", "at": 1, "reason": "no answer"})), (true, 0));
    let mut old = listed(&["Mouse"]);
    (old["state"], old["reason"]) = (json!("stale"), json!("no answer"));
    assert_eq!(said(old), (false, 1));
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
    assert!(texts(&rt).contains(&"No touchpad.".into()));
    // By itself it isn't marked.
    rt.state.open(Hub::Home);
    rt.state.open(Hub::Input);
    settle(&mut rt);
    list(&mut rt);
    assert!(texts(&rt).contains(&"No touchpad.".into()));
    assert!(!rt.elements().iter().any(|e| e.path.ends_with("/input.tap_to_click")));
}

/// Why something isn't there is said plainly, and what needs an adapter can't be pressed without.
#[test]
fn what_is_not_there_is_said_plainly() {
    let gone = |reason: &str| Reading { reason: Some(reason.into()), ..reading(State::Unavailable, []) };
    let mut s = machine(Hub::Displays);
    s.metrics.put(Metric::DisplaysNightLightTemperature, gone("night light is off"));
    s.metrics.put(Metric::DisplaysBrightness, gone("omarchy-brightness is not installed"));
    let all = texts(&app(s, (1040.0, 1200.0)));
    assert!(all.contains(&"Night light is off".into()), "{all:?}");
    assert!(all.contains(&"Not available: omarchy-brightness is not installed".into()), "{all:?}");

    let cases = [
        (Hub::Bluetooth, Metric::BluetoothPowered, "bluetooth.scan button", "Bluetooth"),
        (Hub::Network, Metric::NetworkWifi, "network.wifi_scan button", "Wi-Fi"),
    ];
    for (hub, radio, scan, name) in cases {
        let shown = |reason: &str| {
            let mut s = machine(hub);
            s.metrics.put(radio, gone(reason));
            let rt = app(s, (1040.0, 2000.0));
            let ready = rt.elements().into_iter().find(|e| e.path.ends_with(scan)).unwrap().focusable;
            (ready, texts(&rt).contains(&format!("Needs a {name} adapter.")))
        };
        assert_eq!(shown(&format!("no {name} adapter")), (false, true), "{hub:?}");
        // It could be there.
        assert_eq!(shown("a-tool is not installed"), (true, false), "{hub:?}");
    }
}

/// What ends the session asks first, whatever it is.
#[test]
fn a_session_does_not_end_by_a_slip() {
    let cases = [
        ("power.log_out", "Log out?", "Log out"),
        ("power.restart", "Restart?", "Restart"),
        ("power.shut_down", "Shut down?", "Shut down"),
    ];
    for (action, title, button) in cases {
        let mut rt = app(machine(Hub::Power), (1040.0, 1400.0));
        press(&mut rt, &format!("{action} button"));
        let Some(Overlay::Dialog(dialog)) = &rt.state.overlay else { panic!("{action} didn't ask") };
        assert_eq!((dialog.title.as_str(), dialog.button.as_str()), (title, button));
        assert!(dialog.danger && dialog.body.contains("saved"), "{}", dialog.body);
        assert!(rt.state.metrics.unsent.is_empty(), "{action} didn't wait for the answer");
        // Escape is no.
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty(), "{action}");
    }
}

/// A setting that isn't there says why, and not what it would do.
#[test]
fn a_missing_setting_leaves_out_its_hint() {
    let said = |state: State, reason: &str, values: Vec<(String, Value)>| {
        let mut s = machine(Hub::Power);
        let now = Reading { reason: Some(reason.into()), values: values.into_iter().collect(), ..reading(state, []) };
        s.metrics.put(Metric::BatteryChargeLimit, now);
        let rt = app(s, (480.0, 1200.0));
        let row = rect_of(&rt, "/battery.charge_limit");
        let hint = texts(&rt).iter().any(|t| t.starts_with("Stops short of full"));
        let why = rt.elements().into_iter().find(|e| e.text.as_deref().is_some_and(|t| t.contains("limit charging")));
        (hint, row[3], why.map(|e| e.rect[2]))
    };
    let why = "this machine can't limit charging";
    let (hint, height, room) = said(State::Unavailable, why, Vec::new());
    let needs = rune::text::advance("This machine can't limit charging", atmos::theme::type_::VALUE);
    assert!(!hint && height < 56.0, "{height} high");
    assert!(room.is_some_and(|room| room >= needs - 0.5), "{room:?} of {needs}");
    // With a value there is something to explain.
    assert!(said(State::Ok, "", vec![(String::new(), Value::Flag(true))]).0);

    // A longer reason is told in full, in the narrowest window too.
    let cases = [
        (Hub::Input, Metric::InputAcceleration, "A curve of your own is set in ~/.config/hypr/input.lua"),
        (Hub::Displays, Metric::DisplaysBrightness, "The screen doesn't say how bright it is"),
        (Hub::Displays, Metric::DisplaysBrightness, "The screen doesn't say"),
    ];
    for (hub, metric, why) in cases {
        let mut s = machine(hub);
        let reason = why.replacen(|c: char| c.is_uppercase(), &why[..1].to_lowercase(), 1);
        s.metrics.put(metric, Reading { reason: Some(reason), ..reading(State::Unavailable, []) });
        let all = app(s, (480.0, 2000.0)).elements();
        let line = all.iter().find(|e| e.text.as_ref().is_some_and(|t| t.replace('\u{a0}', " ") == why)).unwrap();
        let below = line.path.ends_with("/why");
        let font = if below { atmos::theme::type_::HINT } else { atmos::theme::type_::VALUE };
        let whole = line.rect[2] >= rune::text::advance(why, font) - 0.5 || below && line.rect[3] > 30.0;
        assert!(whole && below == (why.len() > 30), "“{why}” at {:?}", line.rect);
    }
}

/// Why a change failed goes below the row where there is no room beside the control, which stays
/// where it is and keeps the focus.
#[test]
fn a_failed_change_has_room_to_say_why() {
    let why = "hyprctl: the setting could not be written to ~/.config/hypr/atmos.lua: permission denied";
    let mut seen = 0;
    for hub in [Hub::Input, Hub::Displays, Hub::Power, Hub::Sound, Hub::Windows, Hub::System, Hub::Bar, Hub::Idle] {
        let before = app(machine(hub), (480.0, 4000.0)).elements();
        for metric in Metric::ALL.iter().filter(|m| m.writable()) {
            let end = format!("/{}", metric.name());
            let Some(row) = before.iter().find(|e| e.path.ends_with(&end)) else { continue };
            seen += 1;
            let mut s = machine(hub);
            s.metrics.fail(metric.name(), why.into());
            let after = app(s, (480.0, 4000.0)).elements();
            let Some(line) = after.iter().find(|e| e.path == format!("{}/outcome", row.path)) else {
                panic!("{end} doesn't say why below the row");
            };
            assert!(line.rect[2] > 300.0 && line.rect[3] < 40.0, "{end}: {:?}", line.rect);
            // Everything else in the row is there still, beside each other as before.
            for part in before.iter().filter(|e| e.path.starts_with(&format!("{}/", row.path))) {
                let now = after.iter().find(|e| e.path == part.path).unwrap_or_else(|| panic!("{} is gone", part.path));
                let same = (now.rect[0] - part.rect[0]).abs() < 1.0 && (now.rect[2] - part.rect[2]).abs() < 1.0;
                assert!(same, "{}: {:?}, then {:?}", part.path, part.rect, now.rect);
                assert!(now.rect[1] + now.rect[3] <= line.rect[1] + 0.5, "{} is in the way", part.path);
            }
        }
    }
    assert!(seen > 30, "only {seen} settings");

    // The slider that was just moved can be moved again right away.
    let mut rt = app(machine(Hub::Input), (480.0, 4000.0));
    let focused = |rt: &Runtime<AppState>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path);
    for _ in 0..80 {
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        if focused(&rt).is_some_and(|path| path.contains("/input.sensitivity/")) {
            break;
        }
    }
    let on = focused(&rt).filter(|path| path.contains("/input.sensitivity/")).expect("the slider has the focus");
    rt.state.metrics.fail("input.sensitivity", why.into());
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.elements().iter().any(|e| e.path.ends_with("/input.sensitivity/outcome")));
    assert_eq!(focused(&rt), Some(on));
}

/// Pictures of one pixel.
const RED: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc8\xa0\xa0\x00\x00\x02\xa4\x01\x01\xe3L\xa7-\x00\x00\x00\x00IEND\xaeB`\x82";
const BLUE: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9ccPP8\x00\x00\x01d\x01\x01\xa4\xa1\x91.\x00\x00\x00\x00IEND\xaeB`\x82";

/// The picture of the account is shown and not named, also a new one under the old name. One that
/// can't be shown has its name at least.
#[test]
fn the_account_shows_its_picture() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("face");
    let page = |rt: &mut Runtime<AppState>| {
        // Decoding is done by threads of its own. Only that it is done draws the page again.
        rt.invalidate();
        for _ in 0..200 {
            settle(rt);
            let ends = |end: &str| rt.elements().iter().any(|e| e.path.ends_with(end));
            if !ends("/picture/nobody") {
                return (ends("/accounts.picture/control/picture"), ends("/accounts.picture value"));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the picture is never ready");
    };
    let mut s = machine(Hub::Accounts);
    s.metrics.put(Metric::AccountsPicture, single(State::Ok, Value::Text(file.display().to_string())));
    let mut rt = app(s, (560.0, 1000.0));
    rt.poll = Some(atmos::live::poll);
    assert_eq!(page(&mut rt), (false, true), "there is no such file");
    let id = |rt: &Runtime<AppState>| rt.state.pictures.borrow_mut().of(&file).unwrap().id();

    std::fs::write(&file, RED).unwrap();
    assert_eq!(page(&mut rt), (true, false));
    let (red, row) = (id(&rt), rect_of(&rt, "/accounts.picture"));
    assert_eq!(row[3], 56.0, "it makes the row higher");
    std::fs::write(&file, [BLUE, b"more"].concat()).unwrap();
    assert_eq!(page(&mut rt), (true, false));
    assert_ne!(id(&rt), red, "it is still the old one");

    std::fs::write(&file, "RIFF, as a WebP has it").unwrap();
    assert_eq!(page(&mut rt), (false, true));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Wallpapers are chosen by their looks, one without a preview by its name. The one in use is among
/// the first, and the rest are a press away.
#[test]
fn wallpapers_are_chosen_by_their_picture() {
    let row =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": false});
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceWallpapers, Reading { rows: (0..10).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text("/w/8.jpg".into())));
    let mut rt = app(s, (1040.0, 2000.0));
    let names = |rt: &Runtime<AppState>| texts(rt).into_iter().filter(|t| t.starts_with("Number")).collect::<Vec<_>>();
    assert_eq!(names(&rt), ["Number 8", "Number 0", "Number 1", "Number 2", "Number 3", "Number 4"]);
    press(&mut rt, "more-wallpapers");
    settle(&mut rt);
    assert_eq!(names(&rt), (0..10).map(|i| format!("Number {i}")).collect::<Vec<_>>());

    let card = |rt: &Runtime<AppState>| rect_of(rt, "/wallpaper-∕w∕2.jpg");
    let before = card(&rt);
    press(&mut rt, "wallpaper-∕w∕2.jpg");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.wallpaper", "value": "/w/2.jpg"}));
    assert!(texts(&rt).contains(&"Applying…".into()));
    rt.state.metrics.answer(1_000_001, Err("File does not exist: /w/2.jpg".into()));
    rt.invalidate();
    settle(&mut rt);
    let told: Vec<_> =
        rt.elements().into_iter().filter(|e| e.text.as_deref().is_some_and(|t| t.contains("not exist"))).collect();
    assert!(told.len() == 1 && told[0].path.contains("2.jpg/"), "{told:?}");
    assert_eq!(card(&rt), before);

    // Where to put one's own is told in full in the narrowest window.
    let rt = app(machine(Hub::Appearance), (480.0, 2000.0));
    let (hint, page) = (rect_of(&rt, "/where/hint"), rect_of(&rt, "/wallpapers-block"));
    assert!(hint[0] + hint[2] <= page[0] + page[2] + 0.5 && hint[3] > 20.0, "{hint:?} in {page:?}");
}

/// Apps have their icons in front, and the names of those without one are in line with the rest,
/// also while the list is being read.
#[test]
fn apps_have_their_icons() {
    for window in [(1040.0, 1400.0), (480.0, 1400.0)] {
        let rt = app(machine(Hub::Applications), window);
        let all = rt.elements();
        let of = |start: &str, end: &str| {
            let of = all.iter().filter(|e| e.path.contains(start) && e.path.ends_with(end));
            of.map(|e| e.rect).collect::<Vec<_>>()
        };
        for list in ["/list apps.installed ", "/list apps.startup "] {
            let (icons, labels) = (of(list, "/icon"), of(list, "/labels"));
            assert_eq!((icons.len(), labels.len()), (3, 3), "{list}");
            for (icon, label) in icons.iter().zip(&labels) {
                assert_eq!((icon[2], icon[3], label[0] - icon[0]), (28.0, 28.0, 40.0), "{list}");
            }
        }
        // Pages without apps have none.
        let services = app(machine(Hub::Services), window).elements();
        assert!(!services.iter().any(|e| e.path.contains("/list ") && e.path.ends_with("/icon")));

        let mut s = machine(Hub::Applications);
        s.metrics.put(Metric::AppsInstalled, reading(State::Pending, []));
        let rt = app(s, window);
        let blank = rect_of(&rt, "/list apps.installed reading 0/labels");
        assert_eq!(blank[0], of("/list apps.installed ", "/labels")[0][0]);
    }
}

/// What stands for a list that is being read stays in its card, and apart from each other.
#[test]
fn lists_being_read_stay_in_their_cards() {
    let mut seen = 0;
    for &hub in Hub::ALL {
        for width in [420.0, 480.0, 1040.0] {
            let mut s = machine(hub);
            for &metric in Metric::ALL {
                s.metrics.put(metric, reading(State::Pending, []));
            }
            let all = app(s, (width, 1400.0)).elements();
            for control in all.iter().filter(|e| e.path.contains(" reading ") && e.path.ends_with("/control")) {
                let row = control.path.strip_suffix("/control").unwrap();
                let of = |end: &str| all.iter().find(|e| e.path == format!("{row}{end}")).unwrap().rect;
                let (card, labels, hint, control) = (of(""), of("/labels"), of("/labels/hint"), control.rect);
                assert_eq!(control[2], 56.0, "{row} at {width}");
                assert!(control[0] + control[2] <= card[0] + card[2], "{row} at {width}: {control:?} in {card:?}");
                assert!(hint[0] + hint[2] < control[0] && hint[2] > 0.0, "{row} at {width}: {hint:?}, {control:?}");
                assert!(labels[0] >= card[0]);
                seen += 1;
            }
        }
    }
    assert!(seen > 50, "only {seen}");
}

/// The preview of the desktop has the wallpaper in use behind the bar and the windows, or colors
/// where there is no picture of it.
#[test]
fn the_desktop_is_drawn_on_its_wallpaper() {
    let folder = std::env::temp_dir().join(format!("atmos-desktop-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let small = folder.join("small");
    std::fs::write(&small, BLUE).unwrap();
    for hub in [Hub::Bar, Hub::Windows] {
        let drawn = |preview: &str, used: &str| {
            let mut s = machine(hub);
            let rows = vec![json!({"file": "/w/sea.webp", "name": "Sea", "preview": preview, "own": false})];
            s.metrics.put(Metric::AppearanceWallpapers, Reading { rows, ..reading(State::Ok, []) });
            s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(used.into())));
            let mut rt = app(s, (1040.0, 1000.0));
            rt.poll = Some(atmos::live::poll);
            for _ in 0..40 {
                settle(&mut rt);
                let all = rt.elements();
                if let Some(layer) = all.iter().find(|e| e.path.ends_with("/screen/wallpaper")) {
                    let of = |end: &str| all.iter().position(|e| e.path.ends_with(end)).unwrap();
                    assert!(of("/screen/wallpaper") < of("/screen/tiles"), "it hides the windows");
                    return Some((layer.rect, all[of("/screen")].rect));
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            None
        };
        let (layer, screen) = drawn(small.to_str().unwrap(), "/w/sea.webp").expect("the wallpaper");
        assert!(layer.iter().zip(screen).all(|(a, b)| (a - b).abs() <= 1.0), "{hub:?}: {layer:?} on {screen:?}");
        assert_eq!(drawn("", "/w/sea.webp"), None);
        assert_eq!(drawn(small.to_str().unwrap(), "/w/other.webp"), None);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Home says what Wi-Fi and Bluetooth are connected to, and only while they are on.
#[test]
fn home_says_what_is_connected() {
    let device = |name: &str, on: bool| json!({"address": name, "name": name, "kind": "", "connected": on});
    let home = |on: bool, wifi: Reading, devices: Vec<serde_json::Value>| {
        let mut s = machine(Hub::Home);
        for metric in [Metric::NetworkWifi, Metric::BluetoothPowered] {
            s.metrics.put(metric, single(State::Ok, Value::Flag(on)));
        }
        s.metrics.put(Metric::NetworkWifiName, wifi);
        s.metrics.put(Metric::BluetoothDevices, Reading { rows: devices, ..reading(State::Ok, []) });
        let rt = app(s, (1040.0, 900.0));
        let told = |key: &str| {
            let all = spoken(&rt);
            let node = all.iter().map(|(node, _)| node).find(|n| n["key"] == key).unwrap();
            node["description"].as_str().unwrap_or("").to_string()
        };
        let says = |key: &str| {
            let all = rt.elements();
            let state = all.iter().find(|e| e.path.contains(key) && e.path.contains("/labels/") && e.text.is_some());
            assert_eq!(rect_of(&rt, key)[3], rect_of(&rt, "quick audio.muted")[3], "{key} has another height");
            assert!(state.is_some());
            let words = all.iter().filter(|e| e.path.contains(key) && e.path.contains("/labels/"));
            (words.filter_map(|e| e.text.clone()).next_back().unwrap(), told(key))
        };
        [says("quick network.wifi"), says("quick bluetooth.powered")]
    };
    let attic = || single(State::Ok, Value::Text("Attic".into()));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    let one = vec![device("Headset", true), device("Mouse", false)];
    assert_eq!(home(true, attic(), one.clone()), [pair("Attic", "Attic"), pair("Headset", "Headset")]);
    assert_eq!(home(false, attic(), one), [pair("Off", ""), pair("Off", "")]);
    let two = vec![device("Headset", true), device("Mouse", true)];
    let none = || reading(State::Unavailable, []);
    assert_eq!(home(true, none(), two), [pair("On", ""), pair("2 devices", "2 devices")]);
    assert_eq!(home(true, none(), vec![device("Mouse", false)]), [pair("On", ""), pair("On", "")]);
}

/// The waves of a network that aren't lit are still there, in the same place.
#[test]
fn networks_show_how_strong_they_are() {
    let rt = app(machine(Hub::Network), (1040.0, 2000.0));
    let all = rt.elements();
    let of = |end: &str| {
        let of = all.iter().filter(|e| e.path.contains("/list network.wifi_networks ") && e.path.ends_with(end));
        of.map(|e| e.rect).collect::<Vec<_>>()
    };
    assert_eq!(of("/icon/glyph").len(), 3);
    assert_eq!(of("/icon/glyph"), of("/icon/unlit"));
}

/// A program of many processes is one row, that says so and ends them all.
#[test]
fn a_program_is_one_row() {
    let mut s = machine(Hub::Monitor);
    let row = |pid: &str, name: &str, parts: u32| json!({"pid": pid, "name": name, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": parts, "app": "", "icon": ""});
    let rows = vec![row("7", "browser", 13), row("8", "bar", 1)];
    s.metrics.put(Metric::SystemProcesses, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 6000.0));
    let said = texts(&rt);
    for line in ["me · 13 processes", "me · process 8"] {
        assert!(said.iter().any(|t| t == line), "{line}: {said:?}");
    }
    press(&mut rt, "list system.processes 7 button 1");
    let said = texts(&rt);
    let question = "All 13 of its processes are stopped at once. What it hasn't saved is lost.";
    assert!(said.iter().any(|t| t == question), "{said:?}");
}

/// Home says how the battery is doing, or on a machine without one how long it has been on.
#[test]
fn home_has_the_battery_if_there_is_one() {
    let tile = |charge: Reading, state: &str, time: Option<f64>| {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::BatteryCharge, charge);
        s.metrics.put(Metric::BatteryState, single(State::Ok, Value::Text(state.into())));
        let none = || reading(State::Unavailable, []);
        s.metrics.put(Metric::BatteryTimeLeft, time.map_or_else(none, |t| single(State::Ok, Value::Number(t))));
        let rt = app(s, (1040.0, 900.0));
        let all = rt.elements();
        let tile: Vec<_> = all.iter().filter(|e| e.path.contains("/vital-third/")).collect();
        let level = tile.iter().find(|e| e.path.ends_with("/meter/level")).map(|e| e.fill);
        (tile.iter().filter_map(|e| e.text.clone()).collect::<Vec<_>>().join("|").replace('\u{a0}', " "), level)
    };
    let at = |percent: f64| single(State::Ok, Value::Number(percent));
    let (said, fine) = tile(at(81.0), "Discharging", Some(7200.0));
    assert_eq!(said, "Battery|81%|2 h left");
    assert_eq!(tile(at(81.0), "Discharging", None).0, "Battery|81%|On battery");
    assert_eq!(tile(at(60.0), "Charging", Some(3600.0)).0, "Battery|60%|Full in 1 h");
    assert_eq!(tile(at(80.0), "Waiting to charge", None).0, "Battery|80%|Not charging");
    assert_eq!(tile(at(100.0), "Full", None).0, "Battery|100%|Full");
    // It stands out as it runs down, and not once it is plugged in.
    let (low, lowest) = (tile(at(18.0), "Discharging", None).1, tile(at(6.0), "Discharging", None).1);
    assert!(low != fine && lowest != fine && low != lowest);
    assert_eq!(tile(at(6.0), "Charging", None).1, fine);
    let (said, level) = tile(reading(State::Unavailable, []), "Unknown", None);
    assert_eq!((said.as_str(), level), ("Running for|1 h|laptop|Since startup", None));
}

/// Displays are dragged to where they stand, and atmosd is asked once, as one is let go.
#[test]
fn displays_are_arranged_by_dragging() {
    let displays = |rows: &[(&str, [i32; 4])]| {
        let first = machine(Hub::Displays).metrics.get(Metric::DisplaysConnected).rows[0].clone();
        let row = |(name, [x, y, w, h]): &(&str, [i32; 4])| {
            let mut row = first.clone();
            let own = json!({"name": name, "title": format!("Screen {name}"), "x": x, "y": y, "width": w, "height": h});
            own.as_object().unwrap().iter().for_each(|(key, value)| row[key] = value.clone());
            row
        };
        Reading { rows: rows.iter().map(row).collect(), ..reading(State::Ok, []) }
    };
    const A: (&str, [i32; 4]) = ("A", [0, 0, 1440, 960]);
    const B: (&str, [i32; 4]) = ("B", [1440, 0, 1920, 1080]);
    let open = |rows: &[(&str, [i32; 4])]| {
        let mut s = machine(Hub::Displays);
        s.metrics.put(Metric::DisplaysConnected, displays(rows));
        let mut rt = app(s, (1040.0, 1200.0));
        rt.poll = Some(atmos::live::poll);
        rt.on_key = Some(atmos::ui::on_key);
        rt.state.metrics.put(Metric::DisplaysConnected, displays(rows));
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let there = |rt: &Runtime<AppState>, key: &str| rt.elements().iter().any(|e| e.path.ends_with(key));
    let to = |layout: &str| json!({"op": "actions.run", "key": "displays.arrange", "value": {"layout": layout}});
    assert!(!there(&open(&[A]), "/arrangement"), "one alone has nothing to be beside");

    let mut rt = open(&[A, B]);
    let (a, b) = (rect_of(&rt, "display A"), rect_of(&rt, "display B"));
    assert!(a[0] + a[2] <= b[0] && b[2] > a[2] && (a[1] - b[1]).abs() < 0.6, "{a:?} {b:?}");
    let ground = rect_of(&rt, "/displays-ground");
    assert!(a[0] > ground[0] && b[0] + b[2] < ground[0] + ground[2]);

    // To the left of the other. The others make room as it is held, and nothing is asked yet.
    let from = [b[0] + b[2] / 2.0, b[1] + b[3] / 2.0];
    rt.state.metrics.unsent.clear();
    let drag = |rt: &mut Runtime<AppState>, by: [f32; 2]| {
        rt.pointer_down(from[0], from[1]);
        rt.pointer_move(from[0] + by[0], from[1] + by[1]);
        settle(rt);
    };
    let left = -(a[2] + b[2]);
    rt.pointer_move(from[0], from[1]);
    assert_eq!(rt.cursor(), rune::Cursor::Grab);
    drag(&mut rt, [left, 0.0]);
    assert_eq!(rt.cursor(), rune::Cursor::Grabbing);
    assert!((rect_of(&rt, "display B")[0] - (b[0] + left)).abs() < 1.5, "it isn't under the pointer");
    assert!(there(&rt, "/landing") && rt.state.metrics.unsent.is_empty());
    rt.pointer_up(from[0] + left, from[1]);
    settle(&mut rt);
    assert_eq!(asked(&mut rt), to("A=1920x0 B=0x0"));
    assert!(!there(&rt, "/landing"));
    let (a2, b2) = (rect_of(&rt, "display A"), rect_of(&rt, "display B"));
    assert!(b2[0] + b2[2] <= a2[0], "it went back before atmosd answered: {a2:?} {b2:?}");

    // Refused, it goes back and says why.
    rt.state.metrics.fail("displays.arrange A=1920x0 B=0x0", "the displays did not move".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "display B"), b);
    assert!(texts(&rt).contains(&"The displays did not move".into()), "{:?}", texts(&rt));

    // A press alone, or a drag that ends where it began, changes nothing.
    rt.state.metrics.unsent.clear();
    drag(&mut rt, [12.0, 3.0]);
    rt.pointer_up(from[0] + 12.0, from[1] + 3.0);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty() && rt.state.held.is_none());

    // Once it is there and is taken back, it is shown where it was.
    let mut rt = open(&[A, B]);
    rt.state.metrics.unsent.clear();
    drag(&mut rt, [left, 0.0]);
    rt.pointer_up(from[0] + left, from[1]);
    settle(&mut rt);
    for (key, answer) in [("moved", [("A", [1920, 0, 1440, 960]), ("B", [0, 0, 1920, 1080])]), ("back", [A, B])] {
        rt.state.metrics.put(Metric::DisplaysConnected, displays(&answer));
        let id = 1_000_000;
        (id..id + 3).for_each(|id| rt.state.metrics.answer(id, Ok(String::new())));
        rt.invalidate();
        settle(&mut rt);
        let first = rect_of(&rt, "display A")[0] < rect_of(&rt, "display B")[0];
        assert_eq!(first, key == "back", "{key}");
    }

    // Wherever one is taken, there is room to show where it will go.
    const TALL: (&str, [i32; 4]) = ("B", [1440, 0, 1080, 1920]);
    const C: (&str, [i32; 4]) = ("C", [3360, 0, 1920, 1080]);
    for (size, set) in [(1040.0, vec![A, B]), (520.0, vec![A, B]), (1040.0, vec![A, TALL]), (520.0, vec![A, B, C])] {
        for (name, _) in &set {
            for [x, y] in [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
                let mut rt = open(&set);
                rt.set_viewport((size, 1200.0), 1.0);
                settle(&mut rt);
                let [left, top, w, h] = rect_of(&rt, &format!("display {name}"));
                let from = (left + w / 2.0, top + h / 2.0);
                rt.pointer_down(from.0, from.1);
                rt.pointer_move(from.0 + x * 900.0, from.1 + y * 900.0);
                settle(&mut rt);
                let ([gx, gy, gw, gh], [x0, y0, w, h]) = (rect_of(&rt, "/displays-ground"), rect_of(&rt, "/landing"));
                let within = x0 > gx && y0 > gy && x0 + w < gx + gw && y0 + h < gy + gh;
                assert!(within, "{name} by {x} {y} of {} at {size}: {:?}", set.len(), [x0 - gx, y0 - gy, w, h]);
                let [x0, y0, w, h] = rect_of(&rt, &format!("display {name}"));
                let within = x0 >= gx && y0 >= gy && x0 + w <= gx + gw && y0 + h <= gy + gh;
                assert!(within, "{name} by {x} {y} of {} at {size} is out of sight", set.len());
                rt.pointer_up(from.0 + x * 900.0, from.1 + y * 900.0);
            }
        }
    }
}

/// The arrow keys do the same.
#[test]
fn displays_are_arranged_with_the_arrow_keys() {
    let mut s = machine(Hub::Displays);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    second["name"] = json!("DP-1");
    second["title"] = json!("Dell U2723QE");
    second["x"] = json!(1440);
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    let mut rt = app(s, (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("display DP-1"));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    rt.state.metrics.unsent.clear();
    key(&mut rt, Key::Right);
    settle(&mut rt);
    assert!(rt.state.metrics.unsent.is_empty(), "it is at the right already");
    key(&mut rt, Key::Left);
    settle(&mut rt);
    let said = asked(&mut rt)["value"]["layout"].as_str().unwrap().to_string();
    assert!(said.starts_with("eDP-1=") && said.contains(" DP-1="), "{said}");
    assert!(on(&rt), "it lost the focus");
}

/// The menu of an app to open things with has the apps' icons. One without gets a plain one, and a
/// menu where none has any has no room for them.
#[test]
fn a_menu_of_apps_has_their_icons() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-menu-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("icon.png");
    std::fs::write(&file, RED).unwrap();
    let mut s = machine(Hub::Defaults);
    let mut browser = s.metrics.get(Metric::DefaultsBrowser).clone();
    browser.options.iter_mut().filter(|o| !o.icon.is_empty()).for_each(|o| o.icon = file.to_str().unwrap().into());
    s.metrics.put(Metric::DefaultsBrowser, browser);
    let mut rt = app(s, (1040.0, 900.0));
    let under = |rt: &Runtime<AppState>, place: &str| {
        rt.elements().iter().filter(|e| e.path.contains(place) && e.path.ends_with("/icon")).count()
    };
    assert_eq!(under(&rt, "defaults.browser-trigger"), 1);
    assert_eq!(under(&rt, "defaults.agent-trigger"), 0);

    press(&mut rt, "defaults.browser-trigger");
    settle(&mut rt);
    let glyphs = rt.elements().iter().filter(|e| e.path.contains("/option-") && e.path.ends_with("/glyph")).count();
    assert_eq!((under(&rt, "/option-"), glyphs), (2, 1), "Firefox has its own, Chromium a plain one");
    let left = |rt: &Runtime<AppState>, value: &str| rect_of(rt, &format!("option-{value} name"))[0];
    assert_eq!(left(&rt, "firefox"), left(&rt, "chromium"));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    press(&mut rt, "defaults.agent-trigger");
    settle(&mut rt);
    assert_eq!(under(&rt, "/option-"), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

/// The sliders of times have as much room for a minute more as for an hour more.
#[test]
fn times_are_easy_to_hit() {
    let mut s = machine(Hub::Idle);
    s.metrics.put(Metric::IdleLock, single(State::Ok, Value::Number(300.0)));
    let mut rt = app(s, (1040.0, 900.0));
    let set = |rt: &mut Runtime<AppState>| asked(rt)["value"].as_f64().unwrap();
    let [x, y, w, h] = rect_of(&rt, "idle.lock-slider");
    let click = |rt: &mut Runtime<AppState>, part: f32| {
        let at = (x + 8.0 + part * (w - 16.0), y + h / 2.0);
        rt.state.metrics.unsent.clear();
        rt.pointer_down(at.0, at.1);
        rt.pointer_up(at.0, at.1);
        settle(rt);
        set(rt)
    };
    assert_eq!(click(&mut rt, 0.5), 240.0);
    // The knob comes to where it was put, and the next click beside it is another time.
    let knob = rect_of(&rt, "idle.lock-slider/knob");
    assert!((knob[0] + knob[2] / 2.0 - (x + w / 2.0)).abs() < 1.0, "{knob:?}");
    assert_eq!(click(&mut rt, 0.5 + 1.0 / 14.0), 300.0);
    assert_eq!(click(&mut rt, 0.5 + 2.0 / 14.0), 600.0);

    let on = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.focused && e.path.ends_with("idle.lock-slider"));
    for _ in 0..90 {
        if !on(&rt) {
            key(&mut rt, Key::Tab);
        }
    }
    assert!(on(&rt));
    key(&mut rt, Key::Right);
    assert_eq!(set(&mut rt), 900.0);
}

/// A running program has the icon of its app, and one that is no app a plain one in the same place.
#[test]
fn busy_programs_have_their_icons() {
    let folder = std::env::temp_dir().join(format!("atmos-picture-busy-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("icon.png");
    std::fs::write(&file, RED).unwrap();
    let mut s = machine(Hub::Sentinel);
    let mut busy = s.metrics.get(Metric::SystemProcesses).clone();
    busy.rows[0]["icon"] = json!(file.display().to_string());
    s.metrics.put(Metric::SystemProcesses, busy);
    let rt = app(s, (1040.0, 1200.0));
    let all = rt.elements();
    let ends = |end: &str| -> Vec<_> {
        all.iter().filter(|e| e.path.contains("system.processes ") && e.path.ends_with(end)).collect()
    };
    let (icons, glyphs) = (ends("/icon"), ends("/icon/glyph"));
    assert_eq!((icons.len(), glyphs.len()), (3, 2), "{:?}", icons.iter().map(|e| &e.path).collect::<Vec<_>>());
    assert!(icons.iter().all(|e| e.rect[0] == icons[0].rect[0] && e.rect[2] == icons[0].rect[2]));
    std::fs::remove_dir_all(folder).unwrap();
}

/// The sidebar tells on every page how much needs attention, and nothing while nothing does.
#[test]
fn the_sidebar_counts_what_needs_attention() {
    let open = |names: &[&str], width: f32| {
        let mut s = machine(Hub::Sound);
        let rows = names.iter().map(|name| json!({"name": name, "reason": "it broke"})).collect();
        s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
        app(s, (width, 900.0))
    };
    let badge = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.into_iter().filter(|e| e.path.contains("nav-sentinel/trouble")).collect::<Vec<_>>()
    };
    let told = |rt: &Runtime<AppState>| {
        let (node, _) = spoken(rt).into_iter().find(|(node, _)| node["name"] == "Sentinel").unwrap();
        node["description"].as_str().unwrap_or_default().to_string()
    };
    // One of them is about a setting of the open page, which says so itself.
    let rt = open(&["disk sda", "services.user a.service", "audio.volume"], 1040.0);
    assert!(badge(&rt).iter().any(|e| e.text.as_deref() == Some("2")));
    assert_eq!(told(&rt), "2 things need attention");
    let (row, count) = (rect_of(&rt, "nav-sentinel"), rect_of(&rt, "nav-sentinel/trouble/count"));
    assert!((row[0] + row[2] - count[0] - count[2] - 8.0).abs() < 1.0, "{row:?} {count:?}");
    // Folded there is room for a dot.
    let rt = open(&["Hyprland 1"], 600.0);
    let (row, dot) = (rect_of(&rt, "nav-sentinel"), rect_of(&rt, "nav-sentinel/trouble"));
    assert!(dot[0] > row[0] && dot[0] + dot[2] < row[0] + row[2] && badge(&rt).len() == 1, "{row:?} {dot:?}");
    assert_eq!(told(&rt), "1 thing needs attention");
    for width in [1040.0, 600.0] {
        let rt = open(&["audio.volume"], width);
        assert!(badge(&rt).is_empty() && told(&rt).is_empty());
    }
}

/// A slider for what has no effect now is gray, also to be moved for later, and has its color while
/// it is moved.
#[test]
fn a_slider_without_effect_is_gray() {
    let fill = |rt: &Runtime<AppState>, name: &str| {
        let end = format!("{name}-slider/fill");
        rt.elements().into_iter().find(|e| e.path.ends_with(&end)).unwrap_or_else(|| panic!("no {end}")).fill
    };
    let open = |hub: Hub, switch: Metric, on: bool| {
        let mut s = machine(hub);
        s.metrics.put(switch, single(State::Ok, Value::Flag(on)));
        s.metrics.put(Metric::AudioVolume, single(State::Ok, Value::Number(40.0)));
        app(s, (1040.0, 1200.0))
    };
    let on = open(Hub::Sound, Metric::AudioMuted, false);
    let mut muted = open(Hub::Sound, Metric::AudioMuted, true);
    let (blue, gray) = (fill(&on, "audio.volume"), fill(&muted, "audio.volume"));
    assert_ne!(blue, gray);
    assert_eq!(fill(&muted, "audio.microphone_volume"), blue, "only the speakers are muted");
    let told = |rt: &Runtime<AppState>, name: &str| {
        let (node, _) = spoken(rt).into_iter().find(|(n, _)| n["role"] == "slider" && n["name"] == name).unwrap();
        node["description"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!((told(&on, "Volume").as_str(), told(&muted, "Volume").as_str()), ("", "Muted."));

    let [x, y, w, h] = rect_of(&muted, "audio.volume-slider");
    muted.state.metrics.unsent.clear();
    muted.pointer_down(x + w * 0.7, y + h / 2.0);
    settle(&mut muted);
    assert_eq!(fill(&muted, "audio.volume"), blue);
    muted.pointer_up(x + w * 0.7, y + h / 2.0);
    settle(&mut muted);
    assert_eq!(fill(&muted, "audio.volume"), gray);
    assert_eq!(asked(&mut muted)["key"], "audio.volume");

    let (idle, awake) = (open(Hub::Idle, Metric::IdleStayAwake, false), open(Hub::Idle, Metric::IdleStayAwake, true));
    assert_eq!((fill(&idle, "idle.lock"), fill(&awake, "idle.lock")), (blue, gray));
}

/// All lists of programs on a page have an icon, one below the other, so that their names line up.
#[test]
fn the_programs_of_sentinel_line_up() {
    let rt = app(machine(Hub::Sentinel), (1040.0, 1600.0));
    let icons = |list: &str| -> Vec<f32> {
        let all = rt.elements().into_iter().filter(|e| e.path.contains(&format!("list {list} ")));
        all.filter(|e| e.path.ends_with("/icon")).map(|e| e.rect[0]).collect()
    };
    let (busy, ports) = (icons("system.processes"), icons("network.listening"));
    assert_eq!((busy.len(), ports.len()), (3, 4));
    assert!(busy.iter().chain(&ports).all(|x| *x == busy[0]), "{busy:?} {ports:?}");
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

/// What ends or pauses the work on the machine says first what becomes of the open programs.
#[test]
fn the_power_buttons_say_what_becomes_of_programs() {
    let rt = app(machine(Hub::Power), (1040.0, 1200.0));
    let all = spoken(&rt);
    for (name, closes) in
        [("Lock", false), ("Suspend", false), ("Log out", true), ("Restart", true), ("Shut down", true)]
    {
        let (node, _) = all.iter().find(|(n, _)| n["role"] == "button" && n["name"] == name).unwrap();
        let hint = node["description"].as_str().unwrap_or_default();
        assert!(hint.contains("our programs") && hint.contains("Closes") == closes, "{name}: {hint}");
        assert!(texts(&rt).iter().any(|t| t == hint), "{hint}");
    }
}

/// A drive has the icon of its kind. What is kept on it hasn't: how much is free needs the room.
#[test]
fn drives_have_the_icon_of_their_kind() {
    let icons =
        [("NVMe SSD", "solid-state"), ("SSD", "solid-state"), ("Hard disk", "hard-drive-2-line"), ("USB", "usb-stick")];
    for (kind, want) in icons {
        assert_eq!(atmos::ui::icons::device(kind).unwrap().name, want);
    }
    let rt = app(machine(Hub::Disks), (560.0, 900.0));
    let of = |list: &str| {
        let all = rt.elements();
        all.iter().filter(|e| e.path.contains(&format!("list {list} ")) && e.path.ends_with("/icon/glyph")).count()
    };
    assert_eq!((of("disks.drives"), of("disks.mounted")), (3, 0));
}

/// Keys that do several things at once say so with each of them.
#[test]
fn shared_shortcuts_say_what_else_they_do() {
    let mut s = machine(Hub::Keybindings);
    let row = |id: &str, does: &str, also: &str| json!({"id": id, "keys": "Alt + Tab", "does": does, "also": also});
    let rows = [
        row("1", "Focus on next window", "Raise it"),
        row("2", "Raise it", "Focus on next window"),
        row("3", "Alone", ""),
    ];
    s.metrics
        .put(Metric::KeysShortcuts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let rt = app(s, (1040.0, 1200.0));
    let said: Vec<_> = texts(&rt).into_iter().filter(|t| t.starts_with("Also: ")).collect();
    assert_eq!(said, ["Also: Raise it", "Also: Focus on next window"]);
}

/// Home tells whether anything needs attention and leads there. The row keeps its height.
#[test]
fn home_tells_what_needs_attention() {
    let open = |problems: Reading| {
        let mut s = machine(Hub::Home);
        s.metrics.put(Metric::DiagnosticsProblems, problems);
        app(s, (1040.0, 900.0))
    };
    let of = |all: &[&str]| {
        let rows = all.iter().map(|name| json!({"name": name, "reason": "This service failed"})).collect();
        open(Reading { rows, ..reading(State::Ok, []) })
    };
    let told = |rt: &Runtime<AppState>| {
        assert_eq!(rect_of(rt, "open-sentinel")[3], 56.0);
        let all = texts(rt);
        let at = all.iter().position(|t| t.contains("attention") || t.contains("roblems")).unwrap();
        (all[at].clone(), all[at + 1].clone())
    };
    let units = ["a", "b", "c", "d"].map(|name| format!("services.user {name}.service"));
    let units: Vec<_> = units.iter().map(String::as_str).collect();
    let is = |what: &str, which: &str| (what.to_string(), which.to_string());
    let watched = "Disks, drives, services, and Hyprland's configuration";
    assert_eq!(told(&open(Reading::default())), is("Looking for problems", watched));
    // Nobody looks while atmosd is gone.
    let mut rt = open(Reading::default());
    rt.state.metrics.lose(Some("atmosd was not found"));
    rt.state.gone = Some((0.0, true));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), is("Problems can't be looked for", "Not connected"));
    assert_eq!(told(&of(&[])), is("Nothing needs attention", watched));
    // That a setting can't be read is told where it is.
    assert_eq!(told(&of(&["audio.volume"])), is("Nothing needs attention", watched));
    assert_eq!(told(&of(&units[..1])), is("1 thing needs attention", "a"));
    assert_eq!(told(&of(&units[..3])), is("3 things need attention", "a, b, c"));
    let mut rt = of(&units);
    assert_eq!(told(&rt), is("4 things need attention", "a, b, and 2 more"));
    press(&mut rt, "open-sentinel");
    assert_eq!(rt.state.active_hub, Hub::Sentinel);
    let mut rt = of(&units[..1]);
    rt.state.ignore("services.user a.service: This service failed");
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), is("Nothing needs attention", "1 ignored"));
}

/// The value beside a slider can be pressed to type one, also one between its stops.
#[test]
fn a_value_can_be_typed() {
    let mut s = machine(Hub::Idle);
    s.metrics.put(Metric::IdleStayAwake, single(State::Ok, Value::Flag(false)));
    s.metrics.put(Metric::IdleLock, single(State::Ok, Value::Number(300.0)));
    let mut rt = app(s, (1040.0, 1200.0));
    rt.state.metrics.unsent.clear();
    let says = |rt: &Runtime<AppState>, words: &str| texts(rt).iter().any(|t| t == words);

    press(&mut rt, "idle.lock type");
    assert!(says(&rt, "Up to 1 h. 0 is never.") && rt.state.typed("dialog-value") == "5 min", "{:?}", texts(&rt));
    // What it has is selected, so typing replaces it.
    write(&mut rt, "2 h");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(says(&rt, "1 h is the most") && rt.state.overlay.is_some() && rt.state.metrics.unsent.is_empty());
    for _ in 0..3 {
        key(&mut rt, Key::Backspace);
    }
    write(&mut rt, "7");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    let set = asked(&mut rt);
    assert_eq!((&set["key"], &set["value"]), (&json!("idle.lock"), &json!(420.0)));

    // From the keyboard, on the slider itself. Leaving it as it is does nothing.
    let mut rt = app(machine(Hub::Windows), (1040.0, 1600.0));
    rt.state.metrics.unsent.clear();
    for _ in 0..90 {
        if !rt.elements().iter().any(|e| e.focused && e.path.ends_with("windows.gaps_in-slider")) {
            key(&mut rt, Key::Tab);
        }
    }
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(says(&rt, "From 0 px to 40 px."));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());
}

/// A program that is an app has the name that people know, and says its own where that differs.
#[test]
fn programs_have_the_names_of_their_apps() {
    let mut s = machine(Hub::Sentinel);
    let row = |pid: &str, name: &str, app: &str| json!({"pid": pid, "name": name, "app": app, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": 1, "icon": ""});
    let table =
        |rows: Vec<serde_json::Value>| serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(
        Metric::SystemProcesses,
        table(vec![row("1", "chrome", "Google Chrome"), row("2", "ghostty", "Ghostty"), row("3", "atmosd", "")]),
    );
    let port = json!({"id": "a", "protocol": "UDP", "port": 5353, "address": "Everywhere", "program": "chrome", "app": "Google Chrome", "open": true});
    s.metrics.put(Metric::NetworkListening, table(vec![port]));
    let rt = app(s, (1040.0, 1600.0));
    let all = texts(&rt);
    assert_eq!(all.iter().filter(|t| *t == "Google Chrome").count(), 2);
    for want in ["chrome · me · process 1", "Ghostty", "me · process 2", "atmosd", "me · process 3"] {
        assert!(all.iter().any(|t| t == want), "no {want}: {all:?}");
    }
}

/// A password can be looked at while it is typed, and is hidden again in the next dialog.
#[test]
fn a_password_can_be_shown() {
    let mut rt = app(machine(Hub::Network), (1040.0, 2400.0));
    let reveal = "dialog-password-reveal";
    let name = |rt: &Runtime<AppState>| {
        let all = spoken(rt);
        let button = all.iter().find(|(node, _)| node["key"] == reveal).expect("a button that shows it");
        button.0["name"].as_str().unwrap_or_default().to_string()
    };
    press(&mut rt, "network.wifi_join button");
    assert!(rt.find("dialog-name-reveal").is_none(), "a name is no secret");
    write(&mut rt, "Hidden");
    key(&mut rt, Key::Tab);
    write(&mut rt, "corect");
    settle(&mut rt);
    let shown = |rt: &Runtime<AppState>| rt.state.fields["dialog-password"].is_revealed();
    assert!(!shown(&rt) && name(&rt) == "Show password");
    press(&mut rt, reveal);
    assert!(shown(&rt) && name(&rt) == "Hide password");
    // Whoever typed there goes on.
    write(&mut rt, "!");
    settle(&mut rt);
    assert_eq!(rt.state.typed("dialog-password"), "corect!");
    assert!(!spoken(&rt).iter().any(|(node, _)| node.to_string().contains("corect!")), "it is read out");
    press(&mut rt, reveal);
    assert!(!shown(&rt) && name(&rt) == "Show password");
    // By key, and not in the next one.
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(shown(&rt));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    press(&mut rt, "network.wifi_join button");
    assert!(!shown(&rt) && name(&rt) == "Show password");
}

/// The desktop has one command to begin and to end a recording, so "Record" would end the one that runs.
#[test]
fn a_recording_is_not_ended_by_another() {
    let recording = |on: bool| single(State::Ok, Value::Flag(on));
    let mut s = machine(Hub::Capture);
    s.metrics.put(Metric::CaptureRecording, recording(true));
    let mut rt = app(s, (1040.0, 1400.0));
    let first = "Stop the running recording first.";
    let told = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == first).count();
    let buttons = |rt: &Runtime<AppState>| {
        let all: Vec<_> = rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("Record")).collect();
        all.iter().map(|e| (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0)).collect::<Vec<_>>()
    };
    assert_eq!((told(&rt), buttons(&rt).len()), (2, 2));
    for (x, y) in buttons(&rt) {
        rt.pointer_down(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x, y);
        settle(&mut rt);
    }
    assert!(rt.state.metrics.unsent.is_empty(), "it would end the recording");
    rt.state.metrics.put(Metric::CaptureRecording, recording(false));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), 0);
    let (x, y) = buttons(&rt)[0];
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "capture.record");
}

/// Omarchy limits what waits for the disk to a number of bytes. The kernel then says 0 for the share
/// of memory, which is no limit of nothing.
#[test]
fn a_fixed_size_is_not_no_share() {
    let mut s = machine(Hub::Tweaks);
    let fixed = "A fixed size now. Moving this makes it a share of memory.";
    s.metrics.put(Metric::TweaksDirtyRatio, single(State::Ok, Value::Number(0.0)));
    let mut rt = app(s, (1040.0, 1200.0));
    let count = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().filter(|t| *t == what).count();
    assert_eq!((count(&rt, "Fixed"), count(&rt, fixed), count(&rt, "0%")), (1, 1, 0));
    // It can still be made a share, by typing one too.
    press(&mut rt, "tweaks.dirty_ratio type");
    write(&mut rt, "15");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!(15.0));

    // And taken back to what it was.
    let mut s = machine(Hub::Changes);
    let change = json!({"id": "1", "at": 1000.0, "name": "tweaks.dirty_ratio", "was": "0", "now": "15"});
    let table = json!({"state": "ok", "at": 1, "rows": [change]});
    s.metrics.put(Metric::AtmosChanges, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1200.0));
    assert_eq!(count(&rt, "Fixed → 15%"), 1);
    let back = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Take back")).expect("a button");
    let (x, y) = (back.rect[0] + back.rect[2] / 2.0, back.rect[1] + back.rect[3] / 2.0);
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["value"], json!(0.0));
}

/// Whether the right thing plays can be heard, and not while it is muted.
#[test]
fn the_sound_can_be_tested() {
    let play = "audio.test button";
    let muted = |on: bool| {
        let mut s = machine(Hub::Sound);
        s.metrics.put(Metric::AudioMuted, single(State::Ok, Value::Flag(on)));
        app(s, (1040.0, 900.0))
    };
    let mut rt = muted(true);
    press(&mut rt, play);
    assert!(rt.state.metrics.unsent.is_empty() && texts(&rt).contains(&"Turn off Mute first.".into()));
    let mut rt = muted(false);
    press(&mut rt, play);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "audio.test", "value": {}}));

    // Each says what keeps it from being heard, by the name it has on the page. The microphone needs
    // the sound too, and its own switch isn't the one that is meant then.
    let of = |microphone: (bool, f64), sound: (bool, f64)| {
        let mut s = machine(Hub::Sound);
        let muted = [(Metric::AudioMicrophoneMuted, microphone.0), (Metric::AudioMuted, sound.0)];
        let volumes = [(Metric::AudioMicrophoneVolume, microphone.1), (Metric::AudioVolume, sound.1)];
        for (metric, on) in muted {
            s.metrics.put(metric, single(State::Ok, Value::Flag(on)));
        }
        for (metric, volume) in volumes {
            s.metrics.put(metric, single(State::Ok, Value::Number(volume)));
        }
        app(s, (560.0, 900.0))
    };
    let (fine, muted, silent) = ((false, 40.0), (true, 40.0), (false, 0.0));
    let height = |rt: &Runtime<AppState>, action: &str| rect_of(rt, &format!("/{action}"))[3];
    let usual = of(fine, fine);
    for (microphone, sound, action, first) in [
        (muted, fine, "audio.test_microphone", "Turn off Mute microphone first."),
        (silent, fine, "audio.test_microphone", "Turn up Microphone volume first."),
        (fine, muted, "audio.test_microphone", "Turn off Mute under Output first."),
        (fine, silent, "audio.test_microphone", "Turn up Volume under Output first."),
        (fine, muted, "audio.test", "Turn off Mute first."),
        (fine, silent, "audio.test", "Turn up Volume first."),
        (muted, fine, "audio.test", ""),
        (fine, fine, "audio.test_microphone", ""),
    ] {
        let mut rt = of(microphone, sound);
        press(&mut rt, &format!("{action} button"));
        assert_eq!(rt.state.metrics.unsent.is_empty(), !first.is_empty(), "{first}");
        assert!(first.is_empty() || texts(&rt).iter().any(|t| t == first), "{first}");
        assert_eq!(height(&rt, action), height(&usual, action), "{first} makes the row higher");
    }
}

/// A profile says what it would change, before it does, and is only replaced when that is asked for.
#[test]
fn a_profile_says_what_it_changes() {
    let mut s = machine(Hub::Profiles);
    let row = |name: &str, settings: u32, differs: &str| json!({"name": name, "settings": settings, "active": differs.is_empty(), "differs": differs});
    let many = "appearance.dark windows.border bar.position idle.lock idle.dim";
    let rows = [row("Day", 52, ""), row("Night", 52, many), row("Talk", 1, "notifications.do_not_disturb")];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::ProfilesSaved, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let all = texts(&rt);
    for want in ["52 settings", "5 changes: Appearance, Windows, and 2 more", "Changes Notifications: Do Not Disturb"] {
        assert!(all.iter().any(|t| t == want), "no {want}: {all:?}");
    }
    // The one in use is as things are now already.
    assert_eq!(all.iter().filter(|t| *t == "Update").count(), 2);
    press(&mut rt, "list profiles.saved Night button 1");
    assert!(rt.state.metrics.unsent.is_empty(), "it asks first");
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "profiles.update", "value": {"name": "Night"}}));
}

/// A long list can be put in another order, which stays as its readings come and the pointer is on it.
#[test]
fn a_list_can_be_sorted_otherwise() {
    let mut s = machine(Hub::Sentinel);
    let row = |i: usize, cpu: f64, memory: f64| json!({"pid": format!("{i}"), "name": format!("prog{i}"), "app": "", "user": "me", "own": true, "cpu": cpu, "memory": memory, "parts": 1, "icon": ""});
    let table = |heavy: usize| {
        let rows: Vec<_> =
            (0..12).map(|i| row(i, 50.0 - i as f64, if i == heavy { 9e9 } else { 1e6 * (i + 1) as f64 })).collect();
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    s.metrics.put(Metric::SystemProcesses, table(7));
    let mut rt = app(s, (1040.0, 1600.0));
    let first = |rt: &Runtime<AppState>| texts(rt).into_iter().find(|t| t.starts_with("prog")).unwrap();
    assert_eq!(first(&rt), "prog0");
    press(&mut rt, "list system.processes order-Memory");
    assert_eq!(first(&rt), "prog7");
    // While the pointer is there no row moves, whatever comes.
    rt.state.metrics.put(Metric::SystemProcesses, table(4));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(first(&rt), "prog7");
    rt.pointer_move(5.0, 5.0);
    settle(&mut rt);
    assert_eq!(first(&rt), "prog4");
    press(&mut rt, "list system.processes order-Processor");
    assert_eq!(first(&rt), "prog0");

    // The largest packages, for a list that is made once for each reading.
    let mut s = machine(Hub::Software);
    let row = |i: usize| json!({"name": format!("prog{i:02}"), "version": "1", "about": "", "size": 1000 * (i % 7), "source": "Package"});
    let rows: Vec<_> = (0..12).map(row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1600.0));
    assert_eq!(first(&rt), "prog00");
    press(&mut rt, "list software.packages order-Size");
    assert_eq!(first(&rt), "prog06");
}

/// A search without results keeps what was typed and offers another, and one for a shortcut goes on
/// in their list.
#[test]
fn a_search_is_no_dead_end() {
    let s = machine(Hub::Home);
    let row = |i: usize| json!({"id": format!("{i}"), "keys": "Super + V", "does": if i == 30 { "Clipboard manager".into() } else { format!("Thing {i}") }, "also": ""});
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

    write(&mut rt, "clipbo");
    settle(&mut rt);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Keybindings);
    assert_eq!(rt.state.typed("list keys.shortcuts"), "clipboard");
    rt.state.metrics.put(Metric::KeysShortcuts, serde_json::from_value(table).unwrap());
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).contains(&"Clipboard manager".into()) && !texts(&rt).contains(&"Thing 3".into()));
    let row = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Clipboard manager")).unwrap().rect;
    assert!(row[1] > 40.0 && row[1] + row[3] < 480.0, "{row:?}");
}

/// The next window shows charts and lists the way they were left in the last one.
#[test]
fn a_window_opens_as_the_last_was_left() {
    let mut rt = app(machine(Hub::Monitor), (1040.0, 900.0));
    press(&mut rt, "span-Month");
    let next = AppState::remembering(rt.state.prefs.clone());
    assert_eq!((next.span, next.turned.len()), (Span::Month, 0));
    rt.state.turn(Metric::SoftwarePackages, true);
    let next = AppState::remembering(rt.state.prefs.clone());
    assert_eq!((next.span, next.turned.as_slice()), (Span::Month, &[Metric::SoftwarePackages][..]));

    // A list too short to have the control is in its usual order.
    let mut s = machine(Hub::Software);
    let usual = texts(&app(machine(Hub::Software), (1040.0, 900.0)));
    s.turned = next.turned;
    assert_eq!(texts(&app(s, (1040.0, 900.0))), usual);
}

/// A row of a list with nothing but a switch is that switch, by its name too, as a setting is.
#[test]
fn a_row_with_only_a_switch_is_one() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 900.0));
    let row = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.role == "switch").map(|e| (e.key.clone().unwrap(), e.rect)).unwrap()
    };
    let (key, [x, y, w, h]) = row(&rt);
    assert!(w > 400.0, "{key} is {w} wide");
    // On the name, on the empty middle, and on the switch itself.
    for at in [x + 70.0, x + w / 2.0, x + w - 30.0] {
        let before = rt.state.metrics.unsent.len();
        rt.pointer_move(at, y + h / 2.0);
        rt.pointer_down(at, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(at, y + h / 2.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.metrics.unsent.len() > before, "nothing at {at}");
        rt.state = machine(Hub::Applications);
        rt.invalidate();
        settle(&mut rt);
    }
    // Its words are said once.
    let node = spoken(&rt).into_iter().map(|(node, _)| node).find(|n| n["key"] == key.as_str()).unwrap();
    assert!(node["name"].as_str().unwrap().starts_with("Starts at login: "));
    let name = node["name"].as_str().unwrap().trim_start_matches("Starts at login: ").to_string();
    assert!(!node["children"].to_string().contains(&name), "{}", node["children"]);

    // Beside buttons, a switch is only itself.
    let rt = app(machine(Hub::Services), (1040.0, 900.0));
    assert!(rt.elements().iter().filter(|e| e.role == "switch").all(|e| e.rect[2] < 60.0));
}

/// The test of the microphone says when to speak, and when that is over.
#[test]
fn the_microphone_test_says_when_to_speak() {
    let mut s = machine(Hub::Sound);
    for muted in [Metric::AudioMicrophoneMuted, Metric::AudioMuted] {
        s.metrics.put(muted, single(State::Ok, Value::Flag(false)));
    }
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let row = |rt: &Runtime<AppState>| rect_of(rt, "/audio.test_microphone");
    let before = row(&rt);
    // `press` lets a second and a half pass.
    press(&mut rt, "audio.test_microphone button");
    assert!(says(&rt, "Speak now…") && !says(&rt, "Working…"));
    settle(&mut rt);
    settle(&mut rt);
    assert!(says(&rt, "Playing it back…") && !says(&rt, "Speak now…"));
    assert_eq!(row(&rt), before);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.invalidate();
    settle(&mut rt);
    assert!(!says(&rt, "Playing it back…") && rt.state.listening.is_none());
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

/// A page that is chosen while it is open goes back to its top.
#[test]
fn the_open_page_goes_to_its_top() {
    let mut rt = app(machine(Hub::Monitor), (1040.0, 700.0));
    rt.poll = Some(atmos::live::poll);
    let down = |rt: &mut Runtime<AppState>| {
        rt.wheel(700.0, 400.0, -500.0);
        settle(rt);
        assert!(rt.state.scrolled.get()[0] > 400.0);
    };
    down(&mut rt);
    press(&mut rt, "nav-monitor");
    assert_eq!((rt.state.scrolled.get()[0], rt.state.active_hub), (0.0, Hub::Monitor));
    // By the search too, but what it finds on the page is gone to instead.
    down(&mut rt);
    press(&mut rt, "search");
    write(&mut rt, "monitor");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.scrolled.get()[0], 0.0);
    // It isn't one more page to go back from.
    assert!(rt.state.behind.is_empty());
}

/// All that Atmos has changed is taken back from a window that asks, not by the press itself.
#[test]
fn everything_can_be_taken_back() {
    let mut rt = app(machine(Hub::Changes), (1040.0, 900.0));
    press(&mut rt, "atmos.reset button");
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "atmos.reset", "value": {}}));
    rt.state.metrics.answer(1_000_001, Ok("Answer in the window that opens.".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t == "Answer in the window that opens."));
}

/// A picture of one's own becomes the wallpaper, also one that a camera has named in capitals.
#[test]
fn a_wallpaper_can_be_added() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1400.0));
    press(&mut rt, "appearance.add_wallpaper button");
    let kinds = rt.file_dialog().expect("it asks for a file").1.filters[0].1.clone();
    assert!(["jpg", "JPG", "webm"].iter().all(|kind| kinds.iter().any(|k| k == kind)), "{kinds:?}");
    // Nothing happens without one.
    rt.resolve_file_dialog(None).unwrap();
    settle(&mut rt);
    assert!(rt.state.metrics.attempt(Metric::AppearanceWallpaper).is_none());
    press(&mut rt, "appearance.add_wallpaper button");
    rt.resolve_file_dialog(Some("/data/IMG_1.JPG".into())).unwrap();
    settle(&mut rt);
    let want = json!({"op": "actions.run", "key": "appearance.add_wallpaper", "value": {"file": "/data/IMG_1.JPG"}});
    assert_eq!(asked(&mut rt), want);
}

/// What was added can be removed, which asks first. What came with the theme can't.
#[test]
fn an_added_wallpaper_can_be_removed() {
    let row =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": i > 1});
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceWallpapers, Reading { rows: (0..4).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text("/w/3.jpg".into())));
    let mut rt = app(s, (1040.0, 1400.0));
    let of = |i: usize| format!("wallpaper-∕w∕{i}.jpg remove");
    assert_eq!((0..4).map(|i| rt.find(&of(i)).is_some()).collect::<Vec<_>>(), [false, false, true, true]);
    let height = |rt: &Runtime<AppState>, i: usize| rect_of(rt, &format!("/wallpaper-∕w∕{i}.jpg"))[3];
    let first = height(&rt, 0);
    assert!((1..4).all(|i| height(&rt, i) == first), "a card is higher than another");
    let name = |i: usize| rect_of(&rt, &format!("/wallpaper-∕w∕{i}.jpg name"))[1];
    assert_eq!(name(1), name(2), "their names are in line");

    // The arrow keys come by it, and it is pressed as any button.
    press(&mut rt, "wallpaper-∕w∕3.jpg");
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Enter);
    assert!(texts(&rt).iter().any(|t| t.contains("another wallpaper is shown")), "{:?}", texts(&rt));
    key(&mut rt, Key::Escape);
    press(&mut rt, &of(2));
    assert!(texts(&rt).contains(&"Remove Number 2?".into()));
    assert!(texts(&rt).contains(&"The file goes to the trash.".into()));
    press(&mut rt, "dialog-accept");
    let want = json!({"op": "actions.run", "key": "appearance.remove_wallpaper", "value": {"file": "/w/2.jpg"}});
    assert_eq!(asked(&mut rt), want);
    assert!(texts(&rt).contains(&"Removing…".into()));
    assert_eq!(height(&rt, 2), first);
    rt.state.metrics.answer(1_000_001, Err("it is still in use, so it was not removed".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t.contains("still in use")));
    assert_eq!(height(&rt, 2), first);
}

/// What goes hands the focus on, to what is beside it, so that Tab goes on from there and not from
/// the start of the window.
#[test]
fn what_is_removed_hands_on_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        let has = |node: &Json| node["states"].as_array().is_some_and(|all| all.iter().any(|state| state == "focused"));
        let node = spoken(rt).into_iter().find(|(node, _)| has(node))?.0;
        node["name"].as_str().map(str::to_string)
    };
    /// Has all of them but the one with this name.
    fn put(s: &mut AppState, table: Metric, rows: &[Json], but: &str) {
        let rows = rows.iter().filter(|row| row["name"] != but).map(|row| serde_json::from_value(row.clone()).unwrap());
        s.metrics.put(table, Reading { rows: rows.collect(), ..reading(State::Ok, []) });
    }
    let remove = |hub: Hub, table: Metric, rows: &[Json], button: &str, name: &str| {
        let mut s = machine(hub);
        put(&mut s, table, rows, "");
        let mut rt = app(s, (1040.0, 1400.0));
        press(&mut rt, button);
        press(&mut rt, "dialog-accept");
        put(&mut rt.state, table, rows, name);
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.invalidate();
        settle(&mut rt);
        focused(&rt)
    };
    let variable = |name: &str| json!({"name": name, "value": "1", "mine": true});
    let variables = ["A", "B", "C"].map(variable);
    for (gone, then) in [("A", "Change: B"), ("B", "Change: C"), ("C", "Change: B")] {
        let button = format!("list environment.variables {gone} button 1");
        let next = remove(Hub::Environment, Metric::EnvironmentVariables, &variables, &button, gone);
        assert_eq!((gone, next.as_deref()), (gone, Some(then)));
    }
    // Without another, it is the page.
    let button = "list environment.variables A button 1";
    let next = remove(Hub::Environment, Metric::EnvironmentVariables, &variables[..1], button, "A");
    assert_eq!(next.as_deref(), Some("Add: Add a variable"));

    let wallpaper =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": true});
    let wallpapers: Vec<_> = (0..3).map(wallpaper).collect();
    for (gone, then) in [(0, "Number 1"), (1, "Number 2"), (2, "Number 1")] {
        let (button, name) = (format!("wallpaper-∕w∕{gone}.jpg remove"), format!("Number {gone}"));
        let next = remove(Hub::Appearance, Metric::AppearanceWallpapers, &wallpapers, &button, &name);
        assert_eq!((gone, next.as_deref()), (gone, Some(then)));
    }

    // A page that is no favorite any more stays listed for now, and so does the focus.
    let mut s = machine(Hub::Home);
    s.toggle_favorite(Hub::Disks);
    s.open(Hub::Favorites);
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, "star-disks");
    assert_eq!(focused(&rt).as_deref(), Some("Add to Favorites: Disks"));
}

/// Whatever was in use while the page is open stays in sight to go back to, and no card moves when
/// one is chosen.
#[test]
fn the_last_wallpaper_stays_in_sight() {
    fn put(s: &mut AppState, count: usize, now: usize) {
        let row = |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": i > 7});
        let rows = (0..count).map(row).collect();
        s.metrics.put(Metric::AppearanceWallpapers, Reading { rows, ..reading(State::Ok, []) });
        s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text(format!("/w/{now}.jpg"))));
    }
    let mut rt = app(machine(Hub::Appearance), (1040.0, 2000.0));
    rt.poll = Some(atmos::live::poll);
    let now = |rt: &mut Runtime<AppState>, count, now| {
        put(&mut rt.state, count, now);
        rt.invalidate();
        settle(rt);
        let shown = texts(rt).into_iter().filter_map(|t| t.strip_prefix("Number ")?.parse().ok());
        shown.collect::<Vec<usize>>()
    };
    assert_eq!(now(&mut rt, 9, 8), [8, 0, 1, 2, 3, 4]);
    for chosen in [2, 4, 0, 8] {
        assert_eq!(now(&mut rt, 9, chosen), [8, 0, 1, 2, 3, 4], "{chosen}");
    }
    // One that is added comes first, and the one from before is still there, also when it was the
    // last that had room.
    assert_eq!(now(&mut rt, 9, 4), [8, 0, 1, 2, 3, 4]);
    let added = now(&mut rt, 10, 9);
    assert!(added[0] == 9 && added.len() == 6 && [4, 8].iter().all(|used| added.contains(used)), "{added:?}");
    assert_eq!(now(&mut rt, 10, 4), added);
    assert_eq!(now(&mut rt, 10, 8), added);
    // However many there were, the one in use shows.
    for used in 0..10 {
        let shown = now(&mut rt, 10, used);
        assert!(shown.len() == 6 && shown.contains(&used), "{used}: {shown:?}");
    }
    // Next time only the one in use comes first.
    rt.state.open(Hub::Sound);
    rt.invalidate();
    settle(&mut rt);
    rt.state.open(Hub::Appearance);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(now(&mut rt, 10, 9), [9, 0, 1, 2, 3, 4]);
}

/// A folder is chosen in the desktop's own dialog, which starts where it is now. Only without one is
/// it typed.
#[test]
fn a_folder_is_chosen_not_typed() {
    let change = "capture.screenshot_folder button";
    let folder = std::env::temp_dir().join(format!("atmos-folder-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut s = machine(Hub::Capture);
    // It isn't there yet, but the one it would be in is.
    let now = folder.join("Shots").display().to_string();
    s.metrics.put(Metric::CaptureScreenshotFolder, single(State::Ok, Value::Text(now.clone())));
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, change);
    let (kind, options) = rt.file_dialog().expect("it asks for a folder");
    assert_eq!((kind, options.directory.as_ref()), (rune::FileDialogKind::Folder, Some(&folder)));
    std::fs::remove_dir(&folder).unwrap();
    assert!(texts(&rt).iter().all(|t| t != "New value"));

    // Another press does nothing while it is open.
    press(&mut rt, change);
    assert!(rt.state.overlay.is_none());
    // Nor does the folder that it is already, or none.
    for chosen in [Some(now.into()), None] {
        rt.resolve_file_dialog(chosen).unwrap();
        settle(&mut rt);
        assert!(rt.state.metrics.attempt(Metric::CaptureScreenshotFolder).is_none());
        press(&mut rt, change);
    }
    rt.resolve_file_dialog(Some("/data/my shots".into())).unwrap();
    settle(&mut rt);
    let want = json!({"op": "metrics.set", "key": "capture.screenshot_folder", "value": "/data/my shots"});
    assert_eq!(asked(&mut rt), want);
    rt.state.metrics.answer(1_000_001, Ok(String::new()));

    // The desktop refuses, as here a second one.
    press(&mut rt, change);
    rt.state.choosing = false;
    press(&mut rt, change);
    assert!(matches!(&rt.state.overlay, Some(Overlay::Dialog(dialog)) if dialog.fields.len() == 1));
}

/// Letters of an Arabic word are joined, also once a text with a symbol has been drawn, which has
/// Rune load a font that has the letters one by one. Those are wider.
#[test]
fn a_symbol_leaves_arabic_joined() {
    let (sans, mono) = atmos::theme::FAMILIES;
    let _families = rune::text::with_families(sans, mono);
    let word = "شبكة المنزل الرئيسية";
    for font in [atmos::theme::type_::STRONG, atmos::theme::type_::HINT, atmos::theme::type_::CODE] {
        // Another text each time, as a width is remembered.
        let wide = |end: &str| rune::text::advance(&format!("{word}{end}"), font) - rune::text::advance(end, font);
        let before = wide(" 1");
        rune::text::advance("☕️ Café ← ⌘", font);
        let after = wide(" 2");
        assert!((before - after).abs() < 2.0, "{before} wide, then {after}");
    }
}

/// A report goes where one likes. Where the desktop has no dialog for files, the path is typed.
#[test]
fn a_report_is_saved_where_one_likes() {
    let save = "diagnostics.save button";
    let mut rt = app(machine(Hub::Diagnostics), (1040.0, 900.0));
    press(&mut rt, save);
    let (kind, options) = rt.file_dialog().expect("it asks where");
    assert_eq!((kind, options.file_name.as_deref()), (rune::FileDialogKind::Save, Some("atmos-report.md")));
    rt.resolve_file_dialog(Some("/data/for Ann.md".into())).unwrap();
    settle(&mut rt);
    let want = |file: &str| json!({"op": "actions.run", "key": "diagnostics.save", "value": {"file": file}});
    assert_eq!(asked(&mut rt), want("/data/for Ann.md"));
    rt.state.metrics.answer(1_000_001, Ok("Saved to /data/for Ann.md".into()));

    // The desktop refuses, as here a second one.
    press(&mut rt, save);
    rt.state.choosing = false;
    press(&mut rt, save);
    assert!(texts(&rt).contains(&"Path".into()), "{:?}", texts(&rt));
    assert_eq!(rt.state.field("dialog-file").text, "~/atmos-report.md");
    // The name that is there can be used as it is.
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), want("~/atmos-report.md"));
}

/// A name without spaces is whole where one is asked about it: it tells which one is meant.
#[test]
fn a_long_word_breaks_in_a_dialog() {
    let word = "A".repeat(120);
    let mut s = machine(Hub::Home);
    s.ask(Dialog {
        title: format!("Forget {word}?"),
        body: format!("What needs {word} stops."),
        fields: Vec::new(),
        button: "Forget".into(),
        danger: true,
        target: Target::Set(Metric::SystemHostname),
        step: Step::Asking,
    });
    let rt = app(s, (560.0, 700.0));
    let dialog = rect_of(&rt, "/dialog");
    for (end, font) in [("title", atmos::theme::type_::HEADING), ("text", atmos::theme::type_::BODY)] {
        let within = |path: &str| path.contains("/dialog/") && path.ends_with(&format!("/{end}"));
        let [x, _, w, h] = rt.elements().into_iter().find(|e| within(&e.path)).unwrap().rect;
        assert!(x + w <= dialog[0] + dialog[2], "{end} is wider than the dialog");
        let lines = (rune::text::advance(&word, font) / w).ceil();
        assert!(h >= lines * font.size, "{end} is {h} high, which is too low for {lines} lines");
    }
}

/// Names in a short menu wrap, and one without spaces doesn't lie over the next.
#[test]
fn a_long_word_breaks_in_a_menu() {
    let names = ["A".repeat(120), "many words ".repeat(12), "Short".into()];
    let mut rt = app(choices(&names, "Short"), (560.0, 700.0));
    press(&mut rt, "system.timezone-trigger");
    let mut below = 0.0;
    for name in &names {
        let of = |end: &str| {
            let end = format!("/option-{name}{end}");
            rt.elements().into_iter().find(|e| e.path.ends_with(&end)).unwrap().rect
        };
        let ([_, y, _, h], [_, name_y, _, name_h]) = (of(""), of(&format!("/what/option-{name} name")));
        assert!(y >= below, "an option lies over another");
        assert!(name_y >= y && name_y + name_h <= y + h, "a name of {name_h} is in an option of {h}");
        below = y + h;
    }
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
    let row = |i: usize| json!({"slug": format!("theme-{i}"), "name": format!("Number{i} Night"), "dark": true, "background": "#1a1b26", "foreground": "#a9b1d6", "accent": null});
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

/// The keyboard goes along with a link, and comes back to it. Nothing that can't be seen is ever in the way.
#[test]
fn links_take_the_focus_along() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string())
    };
    let tab = |rt: &mut Runtime<AppState>| {
        key(rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(rt);
        focused(rt)
    };
    let links = [(Hub::Disks, "open-monitor", "span-Day"), (Hub::Accounts, "open-security", "security.firewall")];
    for (from, link, first) in links {
        for width in [1040.0, 600.0] {
            let mut rt = app(machine(from), (width, 700.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            let known = machine(from);
            let steps = (0..80).position(|_| tab(&mut rt).as_deref() == Some(link));
            assert!(steps.is_some(), "Tab doesn't come to {link}");
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            let there = rt.state.active_hub;
            assert_ne!(there, from);
            assert_eq!(focused(&rt).as_deref(), Some("landing"));
            let all = machine(there);
            for metric in atmos::pages::metrics(there) {
                rt.state.metrics.put(metric, all.metrics.get(metric).clone());
            }
            rt.invalidate();
            settle(&mut rt);
            rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
            settle(&mut rt);
            for metric in atmos::pages::metrics(from) {
                rt.state.metrics.put(metric, known.metrics.get(metric).clone());
            }
            rt.invalidate();
            settle(&mut rt);
            assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (from, Some(link)));

            // Tab goes on from the start of the page, and never comes to it again.
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            for metric in atmos::pages::metrics(there) {
                rt.state.metrics.put(metric, all.metrics.get(metric).clone());
            }
            rt.invalidate();
            settle(&mut rt);
            assert_eq!(tab(&mut rt).as_deref(), Some(first));
            for _ in 0..60 {
                assert_ne!(tab(&mut rt).as_deref(), Some("landing"));
            }
        }
    }
}

/// So does "Show", in a list and on a notice, and the keys that move a page still do so after it.
#[test]
fn what_is_shown_has_the_focus() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string())
    };
    let tab_to = |rt: &mut Runtime<AppState>, end: &str, shift: bool| {
        for _ in 0..120 {
            rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift, ..Mods::default() } });
            rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
            settle(rt);
            if focused(rt).is_some_and(|key| key.ends_with(end)) {
                return focused(rt).unwrap();
            }
        }
        panic!("Tab doesn't come to {end}");
    };
    let fill = |rt: &mut Runtime<AppState>| {
        let known = machine(rt.state.active_hub);
        for metric in atmos::pages::metrics(rt.state.active_hub) {
            rt.state.metrics.put(metric, known.metrics.get(metric).clone());
        }
        rt.invalidate();
        settle(rt);
    };
    let start = |hub: Hub, height: f32| {
        let mut rt = app(machine(hub), (1040.0, height));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt
    };

    let mut rt = start(Hub::Sentinel, 700.0);
    let show = tab_to(&mut rt, " show", false);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    fill(&mut rt);
    assert_ne!(rt.state.active_hub, Hub::Sentinel);
    // There is nothing to press in the list of disks.
    assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (Hub::Disks, Some("landing")));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    settle(&mut rt);
    fill(&mut rt);
    assert_eq!((rt.state.active_hub, focused(&rt)), (Hub::Sentinel, Some(show)));

    let mut rt = start(Hub::Network, 1400.0);
    press(&mut rt, "network.speed_test button");
    press(&mut rt, "nav-sound");
    rt.state.metrics.answer(1_000_001, Ok("512 Mbit/s down".into()));
    rt.invalidate();
    settle(&mut rt);
    // Notices are last, and don't stay long.
    tab_to(&mut rt, "toast-show", true);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    fill(&mut rt);
    assert_eq!((rt.state.active_hub, focused(&rt).as_deref()), (Hub::Network, Some("network.speed_test button")));

    let mut rt = start(Hub::Accounts, 500.0);
    tab_to(&mut rt, "open-security", false);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    fill(&mut rt);
    key(&mut rt, Key::End);
    settle(&mut rt);
    assert!(rt.state.scrolled.get()[0] > 0.0, "End goes to the end of the page");
    key(&mut rt, Key::Down);
    settle(&mut rt);
    assert_ne!(rt.state.active_hub, Hub::Security, "Down goes to the next page");
}

/// A key may be let go before what it opened was read. Then the first control of the row is told from its
/// key, and never another than has the focus.
#[test]
fn the_first_control_of_a_row_is_known() {
    use atmos::pages::{Found, Item};
    let mut rt = app(machine(Hub::Home), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    key(&mut rt, Key::Text("/".into()));
    settle(&mut rt);
    write(&mut rt, "inner gaps");
    key(&mut rt, Key::Enter);
    rt.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() });
    settle(&mut rt);
    assert_eq!(rt.state.ringed, None);
    let gaps = machine(Hub::Windows).metrics.get(Metric::WindowsGapsIn).clone();
    rt.state.metrics.put(Metric::WindowsGapsIn, gaps);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.ringed, Some(Ringed::In("windows.gaps_in".into(), 0)));
    key(&mut rt, Key::Tab);
    rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(&mut rt);
    assert_eq!(rt.state.ringed, None, "it goes with the focus");

    let (mut known, mut all) = (0, 0);
    for hub in Hub::ALL {
        let mut rt = app(machine(*hub), (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        let mut rows = Vec::new();
        for item in atmos::pages::of(*hub).iter().flat_map(|section| section.items) {
            rows.push(item.key());
            if let Item::List(list) = item {
                rows.extend(list.entries(&rt.state).iter().map(|entry| format!("{} {}", item.key(), entry.key)));
            }
        }
        if *hub == Hub::Appearance {
            rows.push("theme-catppuccin-latte".into());
        }
        for row in rows {
            let row = row.replace('/', "∕");
            let found = Found { hub: *hub, key: Some(row.clone()), label: "", section: "", thing: None };
            key(&mut rt, Key::Text("/".into()));
            key(&mut rt, Key::Text("a".into()));
            rt.update(move |s: &mut AppState, _| s.lead(&found, ""));
            rt.frame(1.0 / 60.0);
            // Now it has been read.
            rt.state.landing = Some(Landing::Start);
            rt.invalidate();
            rt.frame(1.0 / 60.0);
            let shown: Vec<_> = rt.elements().into_iter().map(|e| (e.path, e.focused, e.focusable)).collect();
            let last = |path: &str| path.rsplit('/').next().unwrap_or_default().to_string();
            let focused =
                shown.iter().find(|(_, focused, _)| *focused).map(|(path, ..)| last(path)).unwrap_or_default();
            let there = |key: &str| shown.iter().any(|(path, ..)| last(path) == key);
            let told = atmos::ui::first_control(&rt.state, &row, there);
            // What can't have the focus shows no ring, whatever its key.
            let takes = |key: &String| shown.iter().any(|(path, _, focusable)| *focusable && last(path) == *key);
            assert!(told.as_ref().is_none_or(|key| *key == focused || !takes(key)), "{told:?}, {focused}");
            all += usize::from(focused != "landing");
            known += usize::from(told.as_ref() == Some(&focused));
        }
    }
    assert!(known * 10 > all * 8, "{known} of {all}");
}

/// The window goes by the text size of the desktop on every page, also when something else changes it.
#[test]
fn every_page_follows_the_text_size() {
    for hub in Hub::ALL {
        let mut rt = app(AppState { active_hub: *hub, ..AppState::default() }, (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        assert_eq!(rt.state.zoom(), 1.0);
        text_size(&mut rt.state, 15.0);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rt.state.zoom(), 1.25, "{hub:?}");
    }
}

/// The banner tells that atmosd is gone. Below it every page stays as it was, and no row says it again.
#[test]
fn a_lost_atmosd_leaves_the_rows_alone() {
    for hub in Hub::ALL {
        let mut rt = app(machine(*hub), (1040.0, 900.0));
        let page = |rt: &Runtime<AppState>| {
            let on = |path: &str| path.contains(&format!("/hub-{}/", hub.slug()));
            rt.elements().into_iter().filter(|e| on(&e.path)).map(|e| (e.path, e.rect, e.text)).collect::<Vec<_>>()
        };
        let before = page(&rt);
        rt.state.metrics.lose(Some("atmosd stopped"));
        rt.invalidate();
        settle(&mut rt);
        let after = page(&rt);
        let changed = before.iter().zip(&after).find(|(before, after)| before != after);
        assert!(changed.is_none() && before.len() == after.len(), "{hub:?}: {changed:?}");
    }
}

/// A tiling desktop resizes a window in one step. What a page looks like then is no different from
/// one that was opened at that size.
#[test]
fn a_page_looks_the_same_however_it_got_its_size() {
    let seen = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().map(|e| (e.path, e.rect.map(f32::round), e.text)).collect::<Vec<_>>()
    };
    let mut wrong = Vec::new();
    // With larger text a window has less room than its size says.
    for (size, widths) in [(13.0, [520.0, 1040.0]), (15.0, [510.0, 720.0]), (20.0, [790.0, 1200.0])] {
        for &hub in Hub::ALL {
            let opened = |width| {
                let mut s = machine(hub);
                text_size(&mut s, size);
                app(s, (width, 720.0))
            };
            let mut rt = opened(1600.0);
            for width in widths {
                rt.set_viewport((width, 720.0), 1.0);
                settle(&mut rt);
                let (got, want) = (seen(&rt), seen(&opened(width)));
                if let Some((got, want)) = got.iter().zip(&want).find(|(got, want)| got != want) {
                    wrong.push(format!("{hub:?} at {size} in {width}: {got:?}, not {want:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} differ\n{}", wrong.len(), wrong.join("\n"));
}

/// How wide the page is said to be is how wide it is.
#[test]
fn the_width_of_the_page_is_known() {
    for size in [(480.0, 720.0), (759.0, 720.0), (760.0, 720.0), (900.0, 720.0), (1600.0, 720.0)] {
        let rt = app(machine(Hub::Home), size);
        let (said, is) = (atmos::ui::page_width(size.0, 1.0), rect_of(&rt, "/page-gutter/page")[2]);
        assert!((said - is).abs() < 0.1, "{size:?}: {said}, but it is {is}");
    }
}

/// A dialog says what it is about to do, or which setting it is for, once.
#[test]
fn dialogs_say_what_they_are_for() {
    let said = |hub, button: &str| {
        let mut rt = app(machine(hub), (1040.0, 1400.0));
        press(&mut rt, button);
        let words = rt.elements().into_iter().filter(|e| e.path.contains("/dialog/body/")).filter_map(|e| e.text);
        let words = words.collect::<Vec<_>>().join("|").replace('\u{a0}', " ");
        let field = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.label).unwrap_or_default();
        (words, field)
    };
    let name = said(Hub::Accounts, "accounts.full_name button");
    assert_eq!(name.1, "Full name");
    assert!(name.0.starts_with("Full name|Asks for your password.|") && !name.0.contains("New value"), "{name:?}");
    let volume = said(Hub::Sound, "audio.microphone_volume type");
    assert!(
        volume.0.starts_with("Microphone volume|From 0% to 100%.") && volume.1 == "Microphone volume",
        "{volume:?}"
    );
    let mut rt = app(machine(Hub::Network), (1040.0, 1400.0));
    let joins =
        |e: &&rune::ElementInfo| e.path.contains("list network.wifi_networks") && e.text.as_deref() == Some("Join");
    let [x, y, w, h] = rt.elements().iter().find(joins).unwrap().rect;
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(matches!(&rt.state.overlay, Some(Overlay::Dialog(dialog)) if dialog.title.starts_with("Join ")));
    let join = said(Hub::Network, "network.wifi_join button");
    assert!(join.0.starts_with("Join another network|Name|") && join.1 == "Name", "{join:?}");
}

/// What is only in Monitor is shown there.
#[test]
fn what_cannot_be_read_can_be_shown() {
    let mut s = machine(Hub::Sentinel);
    let rows = vec![json!({"name": "cpu.usage", "reason": "the counters did not advance"})];
    s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 900.0));
    press(&mut rt, "list diagnostics.problems cpu.usage show");
    assert_eq!(rt.state.active_hub, Hub::Monitor);
}

/// Each color in the key of the memory bar is in the bar, and the two parts are all there is.
#[test]
fn the_memory_bar_and_its_key_agree() {
    let mut s = machine(Hub::Monitor);
    let gib = |n: f64| single(State::Ok, Value::Number(n * 1024.0 * 1024.0 * 1024.0));
    s.metrics.put(Metric::MemoryUsage, single(State::Ok, Value::Number(37.5)));
    s.metrics.put(Metric::MemoryUsed, gib(6.0));
    let rt = app(s, (1040.0, 1200.0));
    let all = rt.elements();
    let at = |end: &str| all.iter().find(|e| e.path.ends_with(&format!("/memory-card/{end}")));
    let text = |end: &str| at(end).and_then(|e| e.text.clone()).unwrap().replace('\u{a0}', " ");
    assert_eq!((text("legend/used/value"), text("legend/free/value")), ("6.0 GB".into(), "10.0 GB".into()));
    assert_eq!(at("legend/used/dot").unwrap().fill, at("bar/used").unwrap().fill);
    assert_eq!(at("legend/free/dot").unwrap().fill, at("bar").unwrap().fill);
    assert!(at("legend/swap/value").is_some() && at("legend/swap/dot").is_none());

    // Nothing in it moves as the readings change.
    let mut rt = rt;
    let swap = rect_of(&rt, "/legend/swap");
    rt.state.metrics.put(Metric::MemoryUsage, single(State::Ok, Value::Number(60.0)));
    rt.state.metrics.put(Metric::MemoryUsed, gib(9.6));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rect_of(&rt, "/legend/swap"), swap);
}

/// Each display has a card of its own, in the order of the drawing, and all is as high while it is
/// being read as it will be.
#[test]
fn each_display_has_a_card() {
    let mut s = machine(Hub::Displays);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    let mut second = both.rows[0].clone();
    let own = json!({"name": "DP-1", "title": "Dell", "x": -1920, "y": 0, "width": 1920, "height": 1080});
    own.as_object().unwrap().iter().for_each(|(key, value)| second[key] = value.clone());
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both.clone());
    let mut rt = app(s, (1040.0, 1400.0));
    rt.poll = Some(atmos::live::poll);
    rt.state.metrics.put(Metric::DisplaysConnected, both);
    rt.invalidate();
    settle(&mut rt);
    let (left, right) = (rect_of(&rt, "/card DP-1"), rect_of(&rt, "/card eDP-1"));
    assert!(left[1] + left[3] < right[1], "{left:?} {right:?}");
    let scale = rect_of(&rt, "/list displays.connected DP-1 Scale row");
    assert!(scale[1] > left[1] && scale[1] + scale[3] <= left[1] + left[3], "{scale:?} isn't in {left:?}");
    let identify = rect_of(&rt, "/displays.identify button");
    assert!(right[1] + right[3] < identify[1]);

    let mut s = machine(Hub::Displays);
    s.prefs = rt.state.prefs.clone();
    s.metrics.put(Metric::DisplaysConnected, reading(State::Pending, []));
    let reading = app(s, (1040.0, 1400.0));
    let while_read = rect_of(&reading, "/displays.identify button");
    assert!((while_read[1] - identify[1]).abs() < 4.0, "{while_read:?} becomes {identify:?}");
}

/// Only what can be taken out is ejected. Its row goes with it, so a toast says that it is safe. Why
/// it failed is told in the row, and nowhere else.
#[test]
fn a_stick_is_ejected() {
    const EJECT: &str = "list disks.drives sdc button 0";
    let toast = |rt: &Runtime<AppState>| rt.elements().iter().any(|e| e.path.contains("/toast-"));
    let start = || {
        let mut rt = app(machine(Hub::Disks), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        rt.state.metrics.unsent.clear();
        press(&mut rt, EJECT);
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "disks.eject", "value": {"device": "sdc"}}));
        rt
    };
    let answer = |rt: &mut Runtime<AppState>, answer: Result<String, String>| {
        let id = 1_000_000;
        (id..id + 3).for_each(|id| rt.state.metrics.answer(id, answer.clone()));
        rt.invalidate();
        settle(rt);
    };
    let without = |rt: &mut Runtime<AppState>| {
        let mut drives = rt.state.metrics.get(Metric::DisksDrives).clone();
        drives.rows.retain(|row| row["device"] != "sdc");
        rt.state.metrics.put(Metric::DisksDrives, drives);
        rt.invalidate();
        settle(rt);
    };
    assert_eq!(texts(&start()).iter().filter(|t| *t == "Eject").count(), 1);

    let good = "You can take out Ultra now.";
    let mut rt = start();
    answer(&mut rt, Ok(good.into()));
    without(&mut rt);
    assert!(toast(&rt) && texts(&rt).contains(&good.into()), "{:?}", texts(&rt));
    assert!(rt.find("toast-show").is_none(), "this is its page");

    let mut rt = start();
    answer(&mut rt, Err("a program still uses it".into()));
    assert!(texts(&rt).iter().any(|t| t.contains("still uses it")) && !toast(&rt), "{:?}", texts(&rt));
    without(&mut rt);
    assert!(!toast(&rt), "it was taken out all the same");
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

/// The small chart of the processor begins with what atmosd recorded before the page was open, and
/// never joins what is far apart.
#[test]
fn the_small_chart_knows_what_was_before() {
    use atmos::metrics::History;
    let mut rt = app(machine(Hub::Home), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let now = 1_800_000_000_000_i64;
    let read = |rt: &mut Runtime<AppState>, at: i64, v: f64| {
        rt.state.metrics.put(Metric::CpuUsage, Reading { at, ..reading(State::Ok, [(String::new(), v)]) });
        rt.invalidate();
        settle(rt);
    };
    let past = |ago: &[i64]| {
        let points = ago.iter().map(|ago| [(now - ago * 1000 - 5000) as f64, 10.0, 5.0, 20.0]).collect();
        History { step_ms: 10_000, points: [(String::new(), points)].into(), ..History::default() }
    };
    let ages = |rt: &Runtime<AppState>, now: i64| -> Vec<i64> {
        rt.state.recent.iter().map(|(at, _)| (now - at) / 1000).collect()
    };
    read(&mut rt, now, 30.0);
    assert_eq!(ages(&rt, now), [0]);
    // Nothing from before a gap.
    rt.state.metrics.put_past(past(&[130, 110, 100, 40, 20, 10]));
    read(&mut rt, now + 2000, 40.0);
    assert_eq!(ages(&rt, now), [40, 20, 10, 0, -2]);
    // The usual pace, with what is too old let go.
    (2..=50).for_each(|i| read(&mut rt, now + i * 2000, 35.0));
    assert_eq!(ages(&rt, now)[..3], [40, 20, 10], "the last that is too old says where the line comes from");
    // Back after a while on other pages.
    read(&mut rt, now + 400_000, 50.0);
    assert_eq!(rt.state.recent.len(), 1);
    // No more than one of what is older than the chart is long.
    rt.state.metrics.put_past(past(&(-39..=0).rev().map(|i| i * 10).collect::<Vec<_>>()));
    read(&mut rt, now + 402_000, 50.0);
    // Two seconds have passed since, so that is the first of these.
    assert_eq!(ages(&rt, now + 400_000)[..2], [120, 110]);
}

/// A variable that is there already isn't lost without a word when one of its name is added.
#[test]
fn adding_a_variable_says_what_it_replaces() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 720.0));
    press(&mut rt, "environment.set button");
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let replaces = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t.contains("which this replaces"));
    write(&mut rt, "EDITO");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    write(&mut rt, "R");
    assert!(says(&rt, "Now “nvim”, which this replaces."), "{:?}", texts(&rt));
    assert!(says(&rt, "Replace"));
    // Another name is another variable.
    write(&mut rt, "S");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    key(&mut rt, Key::Escape);

    // To change one is to replace it: that needs no word.
    press(&mut rt, "list environment.variables OMARCHY_SCREENSHOT_DIR button 0");
    assert!(!replaces(&rt) && !says(&rt, "Replace"));
    key(&mut rt, Key::Escape);

    // One that is new stays new, also when the list has it before the dialog is gone.
    press(&mut rt, "environment.set button");
    write(&mut rt, "NEW");
    key(&mut rt, Key::Tab);
    write(&mut rt, "1");
    press(&mut rt, "dialog-accept");
    let table = json!({"state": "ok", "at": 2, "rows": [{"mine": true, "name": "NEW", "value": "1"}]});
    rt.state.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("dialog-accept").is_some() && !replaces(&rt) && !says(&rt, "Replace"));
}

/// Saving under the name of a profile that is there updates that one, and says so first.
#[test]
fn saving_a_profile_again_replaces_it() {
    let mut rt = app(machine(Hub::Profiles), (1040.0, 720.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let sent = |action: &str, name: &str| json!({"op": "actions.run", "key": action, "value": {"name": name}});
    press(&mut rt, "profiles.save button");
    write(&mut rt, "Days");
    assert!(!says(&rt, "Replace"));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), sent("profiles.save", "Days"));
    rt.state.metrics.answer(1_000_001, Err("the disk is full".into()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);

    key(&mut rt, Key::End);
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(says(&rt, "There is one already, which this replaces.") && says(&rt, "Replace"), "{:?}", texts(&rt));
    press(&mut rt, "dialog-accept");
    assert_eq!(asked(&mut rt), sent("profiles.update", "Day"));
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("dialog-accept").is_none(), "it is done, so the dialog is gone");
}

/// Why a dialog was refused stands at the field that it is about, which gets the keyboard.
#[test]
fn a_refusal_stands_at_its_field() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 720.0));
    rt.poll = Some(atmos::live::poll);
    let fields = ["dialog-name", "dialog-value"];
    let red = |rt: &Runtime<AppState>| {
        let wrong =
            |(node, _): &(Json, bool)| node["states"].as_array().is_some_and(|all| all.contains(&json!("invalid")));
        let all: Vec<_> = spoken(rt).into_iter().filter(wrong).map(|(node, _)| node["name"].clone()).collect();
        ["Name", "Value"].map(|name| all.contains(&json!(name)))
    };
    let typed_in = |rt: &Runtime<AppState>| fields.map(|key| rt.state.fields[key].focused);
    let cases = [
        ("a name is letters, digits and underscores", [true, false]),
        ("LD_PRELOAD is left alone: a wrong value could keep the desktop from starting", [true, false]),
        ("the disk is full", [false, false]),
        ("a namesake runs already", [false, false]),
    ];
    for (i, (reason, at)) in cases.into_iter().enumerate() {
        press(&mut rt, "environment.set button");
        write(&mut rt, "LD_PRELOAD");
        key(&mut rt, Key::Tab);
        write(&mut rt, "x");
        key(&mut rt, Key::Enter);
        rt.state.metrics.answer(1_000_001 + i as u32, Err(reason.into()));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(red(&rt), at, "{reason}");
        assert_eq!(typed_in(&rt), if at[0] { [true, false] } else { [false, true] }, "{reason}");
        let (why, value) = (rect_of(&rt, "/problem"), rect_of(&rt, "/dialog-value-field"));
        assert_eq!(why[1] < value[1], at[0], "{reason}: {why:?} and {value:?}");
        // Typing goes on there, and takes it back.
        write(&mut rt, "Y");
        assert_eq!(rt.state.typed(fields[usize::from(!at[0])]), if at[0] { "LD_PRELOADY" } else { "xY" });
        assert!(red(&rt) == [false, false] && !rt.elements().iter().any(|e| e.path.ends_with("/problem")));
        press(&mut rt, "dialog-cancel");
    }
}

/// Joining a network by its name leads to what has to be put right: the name, or the password.
#[test]
fn joining_says_which_field_is_wrong() {
    let (name, password) = (Some("dialog-name"), Some("dialog-password"));
    for (reason, about) in [
        ("no network called My Home is in reach", name),
        ("a password is 8 to 63 characters", password),
        ("the password was not accepted", password),
        ("a password is needed for this network", password),
        ("no network called My Homes is in reach", None),
        ("the network did not answer. It may be too far away", None),
    ] {
        let mut rt = app(machine(Hub::Network), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        press(&mut rt, "network.wifi_join button");
        write(&mut rt, "My Home");
        key(&mut rt, Key::Tab);
        write(&mut rt, "password");
        key(&mut rt, Key::Enter);
        rt.state.metrics.answer(1_000_001, Err(reason.into()));
        rt.invalidate();
        settle(&mut rt);
        let wrong =
            |(node, _): &(Json, bool)| node["states"].as_array().is_some_and(|all| all.contains(&json!("invalid")));
        assert_eq!(spoken(&rt).iter().filter(|node| wrong(node)).count(), usize::from(about.is_some()), "{reason}");
        // Whoever was in the password stays there if it is about neither.
        let on = ["dialog-name", "dialog-password"].into_iter().find(|key| rt.state.fields[*key].focused);
        assert_eq!(on, about.or(password), "{reason}");
        let above = rect_of(&rt, "/problem")[1] < rect_of(&rt, "/dialog-password-field")[1];
        assert_eq!(above, about == name, "{reason}");
        assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-password")), ("My Home", "password"));
    }
}

/// With several displays each has its own brightness in its card. One alone has it further down.
#[test]
fn each_display_has_its_own_brightness() {
    let two = |s: &mut AppState| {
        let mut rows = s.metrics.get(Metric::DisplaysConnected).rows.clone();
        let more =
            [("name", json!("DP-2")), ("title", json!("Dell U2720Q")), ("x", json!(1440)), ("focused", json!(false))];
        let mut other = rows[0].clone();
        more.into_iter().for_each(|(name, value)| other[name] = value);
        rows.push(other);
        s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    };
    let light = |s: &mut AppState, rows: Json| {
        let rows = rows.as_array().unwrap().clone();
        s.metrics.put(Metric::DisplaysLight, Reading { rows, ..reading(State::Ok, []) });
    };
    let (first, second) = ("displays.brightness eDP-1-slider", "displays.brightness DP-2-slider");
    let rt = app(machine(Hub::Displays), (1040.0, 1600.0));
    assert!(rt.find("displays.brightness-slider").is_some() && rt.find(first).is_none());

    let mut s = machine(Hub::Displays);
    two(&mut s);
    light(&mut s, json!([{"name": "eDP-1", "brightness": 62}, {"name": "DP-2", "brightness": 30}]));
    let mut rt = app(s, (1040.0, 1600.0));
    assert!(rt.find("displays.brightness-slider").is_none(), "of which display?");
    let card = |rt: &Runtime<AppState>, name: &str| rect_of(rt, &format!("/card {name}"));
    for (key, name) in [(first, "eDP-1"), (second, "DP-2")] {
        let (y, card) = (rt.find(key).unwrap().1, card(&rt, name));
        assert!(card[1] < y && y < card[1] + card[3], "{key} is not in its card");
    }
    let height = card(&rt, "DP-2")[3];
    assert!(texts(&rt).contains(&"62%".into()) && texts(&rt).contains(&"30%".into()));

    // Who searches for the setting is led to the first.
    let fill = |rt: &Runtime<AppState>, end: &str| rt.elements().iter().find(|e| e.path.ends_with(end)).unwrap().fill.a;
    let rows = ["/displays.brightness", "/displays.brightness DP-2"];
    assert_eq!(rows.map(|row| fill(&rt, row) > 0.0), [false, false]);
    rt.state.sought = Some("displays.brightness".into());
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rows.map(|row| fill(&rt, row) > 0.0), [true, false]);
    rt.state.sought = None;

    // It sets that one, and shows it at once.
    let set = |to: f64| json!({"op": "actions.run", "key": "displays.set_brightness", "value": {"display": "DP-2", "brightness": to}});
    press(&mut rt, second);
    let to = asked(&mut rt)["value"]["brightness"].as_f64().unwrap();
    assert!((45.0..=55.0).contains(&to), "{to}");
    assert_eq!(rt.state.level(&Lever::of(Metric::DisplaysBrightness, "DP-2")), Some(to));
    assert!(texts(&rt).contains(&"62%".into()) && texts(&rt).contains(&format!("{to:.0}%")));
    key(&mut rt, Key::Right);
    assert_eq!(asked(&mut rt), set(to + 1.0));

    // It can be typed, too.
    press(&mut rt, "displays.brightness DP-2 type");
    assert!(texts(&rt).contains(&"Brightness: Dell U2720Q".into()), "{:?}", texts(&rt));
    write(&mut rt, "400");
    press(&mut rt, "dialog-accept");
    assert!(rt.state.metrics.unsent.is_empty() && texts(&rt).contains(&"100% is the most".into()), "{:?}", texts(&rt));
    write(&mut rt, "\u{8}");
    key(&mut rt, Key::Escape);
    press(&mut rt, "displays.brightness DP-2 type");
    write(&mut rt, "25");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt), set(25.0));

    // One that can't tell says so, and its card is no smaller.
    light(&mut rt.state, json!([{"name": "eDP-1", "brightness": 62}]));
    rt.state.overlay = None;
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find(second).is_none() && texts(&rt).contains(&"This display doesn't say".into()));
    assert!((card(&rt, "DP-2")[3] - height).abs() < 0.6);
}

/// A menu opens with the highlight on what is chosen, and the first arrow moves it, also when the
/// pointer has opened it.
#[test]
fn the_first_arrow_moves_in_a_menu() {
    let trigger = "list displays.connected eDP-1 Scale-trigger";
    let open = || {
        let mut rt = app(machine(Hub::Displays), (1040.0, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        press(&mut rt, trigger);
        rt
    };
    let lit = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let of = all.iter().filter(|e| e.role == "option" && e.fill.a > 0.0);
        of.map(|e| e.path.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    let at = |rt: &Runtime<AppState>| {
        rt.elements().iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap()
    };
    for (arrow, to) in [(Key::Down, "1.6"), (Key::Up, "1.33"), (Key::Text("2".into()), "2")] {
        let mut rt = open();
        assert_eq!((at(&rt), lit(&rt)), ("option-1.57".into(), vec!["option-1.57".to_string()]));
        key(&mut rt, arrow.clone());
        assert_eq!(at(&rt), format!("option-{to}"), "{arrow:?}");
        assert!(!lit(&rt).contains(&"option-1.57".into()), "{arrow:?}: two are lit");
        key(&mut rt, Key::Enter);
        assert_eq!(asked(&mut rt)["value"]["scale"], json!(to));
    }
    // Enter keeps what is chosen, and closes the menu.
    let mut rt = open();
    key(&mut rt, Key::Enter);
    assert!(rt.state.overlay.is_none() && rt.state.metrics.unsent.is_empty());

    // The pointer takes the highlight along, and the arrows go on from there.
    let mut rt = open();
    for (over, lights) in [("option-1.57", "option-1.57"), ("option-2", "option-2"), ("option-1.57", "option-1.57")] {
        let (x, y) = rt.find(over).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert_eq!(at(&rt), lights);
    }
    key(&mut rt, Key::Down);
    assert_eq!(at(&rt), "option-1.6");
}

/// Each display is on trial by itself, and the bar says which it is and what has changed.
#[test]
fn a_trial_says_which_display_it_is() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let (own, dell) = ("Built-in display: 1.57× → 2×", "Dell U2720Q: 3840 × 2160 at 60 Hz → 1920 × 1080 at 60 Hz");
    let rows = vec![
        json!({"name": "displays.set_scale eDP-1", "until": now + 9_500.0, "change": own}),
        json!({"name": "displays.set_mode DP-2", "until": now + 14_500.0, "change": dell}),
    ];
    for window in [(1040.0, 720.0), (560.0, 480.0)] {
        let mut s = machine(Hub::Displays);
        s.metrics.put(Metric::AtmosTrials, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let mut rt = app(s, window);
        let all = texts(&rt);
        assert!(all.contains(&own.into()) && all.contains(&dell.into()), "{all:?}");
        let told = announced(&rt).join(" ");
        assert!(told.contains("Built-in display: 1.57× to 2×. It is taken back by itself"), "{told}");
        // Neither covers the other, and all of what changed can be read.
        let (first, second) =
            (rect_of(&rt, "/trial-displays.set_scale eDP-1"), rect_of(&rt, "/trial-displays.set_mode DP-2"));
        assert!(first[1] + first[3] <= second[1] + 0.6 && second[1] + second[3] <= window.1, "{first:?} {second:?}");
        let (words, keep) = (rect_of(&rt, "DP-2/labels"), rect_of(&rt, "DP-2/trial-keep"));
        assert!(words[0] + words[2] <= keep[0] && keep[0] + keep[2] <= window.0, "{words:?} {keep:?}");
        press(&mut rt, "trial-keep");
        assert_eq!(asked(&mut rt), json!({"op": "trials.keep", "key": "displays.set_scale eDP-1"}));
    }
}

/// There are seconds to answer what is on trial, so keys do from anywhere: the one that ends first.
#[test]
fn keys_answer_what_is_on_trial() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let (first, second) = ("displays.set_scale eDP-1", "displays.set_scale DP-2");
    let trials = |s: &mut AppState, names: &[&str]| {
        let row = |(i, name): (usize, &&str)| json!({"name": name, "until": now + 9_500.0 + i as f64 * 3000.0});
        let rows = names.iter().enumerate().map(row).collect();
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
        let open = s.metrics.table();
        s.metrics.forget_trials(&open);
    };
    let ctrl = |rt: &mut Runtime<AppState>, key: Key| {
        rt.key(KeyEvent { key, mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    for (key_, op) in [(Key::Enter, "trials.keep"), (Key::Command('z'), "trials.undo")] {
        let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        ctrl(&mut rt, key_.clone());
        assert!(rt.state.metrics.unsent.is_empty(), "nothing is on trial");

        trials(&mut rt.state, &[first, second]);
        rt.invalidate();
        settle(&mut rt);
        // The bar says so once, for the one that is meant.
        let says = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == "Ctrl Enter" || *t == "Ctrl Z").count();
        assert_eq!(says(&rt), 2);
        let buttons = |rt: &Runtime<AppState>| {
            ["undo", "keep"].map(|does| rect_of(rt, &format!("/trial-displays.set_scale DP-2/trial-{does}")))
        };
        let were = buttons(&rt);
        // Not while a menu covers it. Closing that leaves the focus on what opened it.
        press(&mut rt, "list displays.connected eDP-1 Scale-trigger");
        ctrl(&mut rt, key_.clone());
        assert!(rt.state.metrics.unsent.is_empty() && rt.state.overlay.is_some());
        key(&mut rt, Key::Escape);
        ctrl(&mut rt, key_.clone());
        assert_eq!(asked(&mut rt), json!({"op": op, "key": first}));
        ctrl(&mut rt, key_.clone());
        assert!(rt.state.metrics.unsent.is_empty(), "it is asked twice");
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        trials(&mut rt.state, &[second]);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!((says(&rt), buttons(&rt)), (2, were), "they move from under the pointer");
        ctrl(&mut rt, key_.clone());
        assert_eq!(asked(&mut rt), json!({"op": op, "key": second}));
        // A small window has no room to say it.
        rt.set_viewport((560.0, 900.0), 1.0);
        settle(&mut rt);
        assert_eq!(says(&rt), 0);
    }
}

/// Two displays of one model are told apart in what is heard, and where a brightness is typed.
#[test]
fn twin_displays_are_told_apart() {
    let mut s = machine(Hub::Displays);
    let one = s.metrics.get(Metric::DisplaysConnected).rows[0].clone();
    let twin = |(i, name): (usize, &str)| {
        let mut row = one.clone();
        for (column, value) in [("name", json!(name)), ("title", json!("Dell U2720Q")), ("x", json!(i * 1440))] {
            row[column] = value;
        }
        row
    };
    let rows = ["DP-1", "DP-2"].into_iter().enumerate().map(twin).collect();
    s.metrics.put(Metric::DisplaysConnected, Reading { rows, ..reading(State::Ok, []) });
    let rows = ["DP-1", "DP-2"].map(|name| json!({"name": name, "brightness": 40})).to_vec();
    s.metrics.put(Metric::DisplaysLight, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    let named: Vec<_> = rt.elements().into_iter().filter(|e| e.role == "slider").filter_map(|e| e.label).collect();
    for name in ["DP-1", "DP-2"] {
        assert_eq!(named.iter().filter(|label| label.contains(name)).count(), 1, "{named:?}");
    }
    press(&mut rt, "displays.brightness DP-2 type");
    assert!(texts(&rt).iter().any(|t| t.starts_with("Brightness") && t.contains("DP-2")), "{:?}", texts(&rt));
}

/// What was pressed in a bar goes with it, so the keyboard goes on to the next bar, then to what
/// made the change, or else to the page. It doesn't start over at the search.
#[test]
fn the_keyboard_goes_on_when_a_bar_goes() {
    let end = |path: &str| path.rsplit('/').next().unwrap().to_string();
    let at = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).map(|e| e.path.clone());
    let tab_to = |rt: &mut Runtime<AppState>, key_: &str| {
        for _ in 0..200 {
            key(rt, Key::Tab);
            if at(rt).is_some_and(|path| end(&path) == key_) {
                return;
            }
        }
        panic!("{key_} isn't reached");
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
    let put = |s: &mut AppState, names: &[&str]| {
        let rows = names.iter().map(|name| json!({"name": name, "until": now + 14_000.0})).collect();
        s.metrics.put(Metric::AtmosTrials, Reading { rows, ..reading(State::Ok, []) });
        let open = s.metrics.table();
        s.metrics.forget_trials(&open);
    };
    let (scale, turn) = ("displays.set_scale eDP-1", "displays.set_rotation eDP-1");
    for (hub, trials, then) in [
        (Hub::Displays, &[scale, turn][..], "list displays.connected eDP-1 Rotation-trigger"),
        (Hub::Displays, &[turn, scale], "list displays.connected eDP-1 Scale-trigger"),
        (Hub::Input, &["input.layout"], "input.layout-trigger"),
    ] {
        let mut s = machine(hub);
        put(&mut s, trials);
        let mut rt = app(s, (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        tab_to(&mut rt, "trial-keep");
        for i in 0..trials.len() {
            key(&mut rt, Key::Text(" ".into()));
            assert_eq!(asked(&mut rt)["key"], json!(trials[i]));
            rt.state.metrics.answer(1_000_001 + i as u32, Ok(String::new()));
            put(&mut rt.state, &trials[i + 1..]);
            rt.invalidate();
            settle(&mut rt);
            match trials.get(i + 1) {
                Some(next) => {
                    let path = at(&rt).expect("nothing has the focus");
                    assert!(path.contains(&format!("/trial-{next}/")), "{path}");
                    tab_to(&mut rt, "trial-keep");
                }
                None => assert_eq!(at(&rt).map(|path| end(&path)).as_deref(), Some(then)),
            }
        }
    }

    // One about another page leaves it on this one, and so does the strip about atmosd.
    let on_page = |rt: &Runtime<AppState>| at(rt).is_some_and(|path| path.contains("/page-area/"));
    let mut s = machine(Hub::Windows);
    put(&mut s, &[scale]);
    let mut rt = app(s, (1040.0, 900.0));
    tab_to(&mut rt, "trial-undo");
    put(&mut rt.state, &[]);
    rt.invalidate();
    settle(&mut rt);
    assert!(on_page(&rt), "{:?}", at(&rt));
    let mut s = machine(Hub::Windows);
    s.metrics.lose(Some("atmosd stopped"));
    s.gone = Some((0.0, true));
    let mut rt = app(s, (1040.0, 900.0));
    tab_to(&mut rt, "try-again");
    rt.state.metrics.lose(None);
    rt.state.gone = None;
    rt.invalidate();
    settle(&mut rt);
    assert!(on_page(&rt), "{:?}", at(&rt));

    // And a message in the corner: to the next one, and then to the page.
    let toast = |key: &str| Toast { key: key.into(), hub: Hub::Sound, text: "No".into(), failed: true, until: None };
    let mut s = machine(Hub::Windows);
    s.toasts = vec![toast("audio.volume"), toast("audio.mute")];
    let mut rt = app(s, (1040.0, 900.0));
    tab_to(&mut rt, "toast-close");
    for left in [1, 0] {
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.toasts.len(), left);
        let path = at(&rt).expect("nothing has the focus");
        assert_eq!(path.contains("/toast-"), left > 0, "{path}");
        assert!(left > 0 || on_page(&rt), "{path}");
        if left > 0 {
            tab_to(&mut rt, "toast-close");
        }
    }
}

/// The text that takes the place of a placeholder starts from a color of the theme. From none it
/// would flash up white.
#[test]
fn placeholders_do_not_flash() {
    for &hub in Hub::ALL {
        let mut s = AppState { active_hub: hub, ..AppState::default() };
        s.prefs.lists.insert("displays list displays.connected".into(), Default::default());
        let rt = app(s, (1040.0, 3000.0));
        let all = rt.elements();
        for blank in all.iter().filter(|e| e.label.as_deref() == Some("Reading") && e.text.is_some()) {
            let color = blank.text_color.unwrap();
            assert!(color.r < 0.99 || color.g < 0.99 || color.b < 0.99, "{hub:?}: {}", blank.path);
        }
    }
}

/// A page that is opened is there at once, however it was opened, and not faded in part by part.
#[test]
fn a_page_does_not_fade_in() {
    for press_ in [true, false] {
        let mut rt = app(machine(Hub::Home), (1040.0, 900.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        if press_ {
            let (x, y) = rt.find("nav-displays").unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        } else {
            rt.update(|s, _| s.open(Hub::Displays));
        }
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let all = rt.elements();
        let title = all.iter().find(|e| e.path.ends_with("/page-header/title")).unwrap();
        assert!(title.text.as_deref() == Some("Displays") && title.opacity > 0.99, "{press_}: {}", title.opacity);
        // Nor does its path slide into place.
        let slash = |rt: &Runtime<AppState>| {
            rt.elements().iter().find(|e| e.text.as_deref() == Some("/") && e.rect[0] > 240.0).unwrap().rect[0]
        };
        let now = slash(&rt);
        settle(&mut rt);
        assert!((slash(&rt) - now).abs() < 0.6, "{press_}: {now} is not {}", slash(&rt));
    }
}

/// With several displays the last time, their page keeps no room for the brightness of only one.
#[test]
fn the_shared_brightness_does_not_flicker() {
    for (rows, shown) in [(2, false), (1, true)] {
        let mut s = AppState { active_hub: Hub::Displays, ..AppState::default() };
        s.prefs.lists.insert("displays list displays.connected".into(), atmos::prefs::Room { rows, height: 200.0 });
        let rt = app(s, (1040.0, 1400.0));
        let light = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t == "Brightness");
        assert_eq!(light(&rt), shown, "{rows}");
    }
}

/// Every text on every page can be read on what is drawn under it, in themes that make it hard.
#[test]
fn every_text_can_be_read_on_what_is_under_it() {
    use atmos::theme::{Paint, contrast, laid};
    let mut poor = std::collections::BTreeMap::new();
    for (theme, colors) in [
        ("everforest", ["#2d353b", "#d3c6aa", "#7fbbb3"]),
        ("starship", ["#1c1c1e", "#f5f5f7", "#ff9f0a"]),
        ("vantablack", ["#000000", "#ffffff", "#8d8d8d"]),
        ("latte", ["#eff1f5", "#4c4f69", "#1e66f5"]),
        ("dazzle dawn", ["#f5f1ea", "#111111", "#00c2ee"]),
    ] {
        let themed = |hub: Hub| {
            let mut s = machine(hub);
            let names = ["background", "foreground", "accent"];
            let rows = names.iter().zip(colors).map(|(name, value)| json!({"name": name, "value": value})).collect();
            s.metrics.put(Metric::AppearanceColors, Reading { rows, ..reading(State::Ok, []) });
            s
        };
        let mut look = |rt: &Runtime<AppState>, place: String| {
            let all = rt.elements();
            let page = Paint::new(rt.state.palette(), false, 1.0).t.bg;
            for e in all.iter().filter(|e| e.opacity > 0.99 && !e.exiting) {
                let (Some(words), Some(color)) = (&e.text, e.text_color) else { continue };
                if words.trim().is_empty() {
                    continue;
                }
                let mut fills = vec![e.fill];
                let mut up = e.parent;
                while let Some(i) = up {
                    fills.push(all[i].fill);
                    up = all[i].parent;
                }
                let under = fills.iter().rev().fold(page, |under, fill| laid(*fill, under));
                let got = contrast(laid(color, under), under);
                if got < 4.49 {
                    poor.entry(format!(
                        "{place}: {words:?} {}",
                        e.path.split('/').rev().take(3).collect::<Vec<_>>().join("<")
                    ))
                    .or_insert_with(Vec::new)
                    .push(format!("{theme} {got:.2}"));
                }
            }
        };
        for hub in Hub::ALL {
            look(&app(themed(*hub), (1040.0, 4000.0)), format!("{hub:?}"));
        }
        let mut s = themed(Hub::Sound);
        on_trial(&mut s);
        look(&app(s, (1040.0, 900.0)), "bar".into());
        let mut s = themed(Hub::Sound);
        s.metrics.lose(Some("atmosd stopped"));
        s.gone = Some((0.0, true));
        look(&app(s, (1040.0, 900.0)), "strip".into());
        let mut s = themed(Hub::Sound);
        s.open_search();
        look(&app(s, (1040.0, 900.0)), "search".into());
        let mut rt = app(themed(Hub::Displays), (1040.0, 900.0));
        press(&mut rt, "list displays.connected eDP-1 Scale-trigger");
        look(&rt, "menu".into());
        let mut rt = app(themed(Hub::System), (1040.0, 2400.0));
        press(&mut rt, "system.hostname button");
        look(&rt, "dialog".into());
    }
    let poor: Vec<_> = poor.iter().map(|(what, where_)| format!("{what}: {}", where_.join(", "))).collect();
    assert!(poor.is_empty(), "\n{}", poor.join("\n"));
}

/// The bar that asks whether to keep a change fades in as one: what is in it can be read soon.
#[test]
fn the_bar_fades_in_as_one() {
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    on_trial(&mut rt.state);
    rt.invalidate();
    (0..4).for_each(|_| {
        rt.frame(1.0 / 60.0);
    });
    let all = rt.elements();
    let of = |end: &str| all.iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).opacity;
    let bar = of("/trial-input.layout");
    assert!(bar < 0.9, "{bar}");
    for part in ["/labels/what", "/labels/left", "/trial-undo/label", "/trial-undo/keys", "/trial-keep/label"] {
        let end = format!("trial-input.layout{part}");
        assert!((of(&end) - bar).abs() < 0.01, "{part}: {} is not {bar}", of(&end));
    }
}

/// Ctrl+Z makes the last setting as it was, then the one before, and says so.
#[test]
fn the_last_change_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>, shift: bool| {
        let mods = Mods { ctrl: true, cmd: true, shift, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
    };
    let sent = |rt: &mut Runtime<AppState>| {
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        let of = |body: &Json| (body["key"].as_str().unwrap_or_default().to_string(), body["value"].clone());
        all.iter().map(of).collect::<Vec<_>>()
    };
    let mut answered = 0;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        answered += 1;
        rt.state.metrics.answer(1_000_000 + answered, how);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let mut rt = app(machine(Hub::Sound), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    undo(&mut rt, false);
    assert!(sent(&mut rt).is_empty(), "nothing was changed yet");

    // A slider that is moved is one change, however many steps it takes.
    for to in [50.0, 60.0, 70.0] {
        rt.state.metrics.set(Metric::AudioMicrophoneVolume, Value::Number(to));
        answer(&mut rt, Ok(String::new()));
    }
    let muted = rt.state.metrics.flag(Metric::AudioMicrophoneMuted).unwrap();
    rt.state.metrics.set(Metric::AudioMicrophoneMuted, Value::Flag(!muted));
    answer(&mut rt, Ok(String::new()));
    // What failed changed nothing.
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(10.0));
    answer(&mut rt, Err("no".into()));
    rt.state.open(Hub::Power);
    rt.invalidate();
    settle(&mut rt);
    sent(&mut rt);

    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "nothing was taken back yet");
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_muted".into(), json!(muted))]);
    assert!(!texts(&rt).iter().any(|t| t.starts_with("Back to")), "it isn't done yet");
    answer(&mut rt, Ok(String::new()));
    let said = if muted { "Back to On" } else { "Back to Off" };
    assert!(texts(&rt).iter().any(|t| t == said), "{:?}", texts(&rt));
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(40.0))]);
    answer(&mut rt, Err("the microphone is gone".into()));
    assert!(texts(&rt).iter().any(|t| t == "The microphone is gone"), "{:?}", texts(&rt));
    // That can be tried again.
    undo(&mut rt, false);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(40.0))]);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt, false);
    assert!(sent(&mut rt).is_empty(), "there is nothing before that");

    // With Shift it goes the other way, to where the slider was left.
    undo(&mut rt, true);
    assert_eq!(sent(&mut rt), [("audio.microphone_volume".into(), json!(70.0))]);
    answer(&mut rt, Ok(String::new()));
    assert!(texts(&rt).iter().any(|t| t == "Changed to 70% again"), "{:?}", texts(&rt));
    undo(&mut rt, true);
    assert_eq!(sent(&mut rt), [("audio.microphone_muted".into(), json!(!muted))]);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "there is nothing after that");
    // Not after something else was changed.
    undo(&mut rt, false);
    answer(&mut rt, Ok(String::new()));
    rt.state.metrics.put(Metric::AudioVolume, single(State::Ok, Value::Number(30.0)));
    rt.state.metrics.set(Metric::AudioVolume, Value::Number(10.0));
    answer(&mut rt, Ok(String::new()));
    sent(&mut rt);
    undo(&mut rt, true);
    assert!(sent(&mut rt).is_empty(), "it goes another way now");
}

/// One display's brightness goes back as well. What no key takes back isn't passed over for an
/// older change, and somebody who types takes back what was typed.
#[test]
fn only_the_last_change_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>| {
        rt.state.metrics.unsent.clear();
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
        std::mem::take(&mut rt.state.metrics.unsent)
    };
    let mut rt = app(machine(Hub::Displays), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    let light = json!({"state": "ok", "at": 1, "rows": [{"name": "eDP-1", "brightness": 62.0}]});
    rt.state.metrics.put(Metric::DisplaysLight, serde_json::from_value(light).unwrap());
    let lever = Lever::of(Metric::DisplaysBrightness, "eDP-1");
    for to in [70.0, 80.0] {
        rt.state.set_level(&lever, to);
    }
    // Also from a page that knows neither the display nor its name.
    rt.state.open(Hub::Power);
    rt.state.metrics.watch(&[]);
    let body = undo(&mut rt);
    let said: Vec<_> = rt.state.taken.values().map(|(_, said)| said.as_str()).collect();
    assert_eq!(said, ["Brightness of Built-in display is back to 62%"]);
    assert_eq!(body.len(), 1);
    assert_eq!((&body[0]["key"], &body[0]["value"]["brightness"]), (&json!("displays.set_brightness"), &json!(62.0)));
    assert!(undo(&mut rt).is_empty());

    let set = |rt: &mut Runtime<AppState>| rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(false));
    rt.state.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(true)));
    set(&mut rt);
    rt.state.open_search();
    rt.invalidate();
    settle(&mut rt);
    assert!(undo(&mut rt).is_empty(), "while something is typed");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    let stop = atmos::metrics::Call::new(atmos::metrics::Action::ServicesStop).with("name", "sshd.service");
    rt.state.run(&stop);
    assert!(undo(&mut rt).is_empty(), "a service was stopped after it");
    rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(true));
    set(&mut rt);
    assert_eq!(undo(&mut rt).len(), 1, "one that comes after is taken back again");
}

/// The switch of a row is taken back too, whatever its page is, and doesn't make older changes forgotten.
#[test]
fn a_switch_of_a_row_is_taken_back() {
    let undo = |rt: &mut Runtime<AppState>, shift: bool| {
        rt.state.metrics.unsent.clear();
        let mods = Mods { ctrl: true, cmd: true, shift, ..Mods::default() };
        rt.key(KeyEvent { key: Key::Command('z'), mods });
        settle(rt);
        let all = std::mem::take(&mut rt.state.metrics.unsent);
        all.iter().map(|body| (body["key"].clone(), body["value"].clone())).collect::<Vec<_>>()
    };
    let service = |on: bool| json!({"name": "a.service", "about": "", "state": "running", "running": true, "failed": false, "at_start": on, "can_enable": true});
    let cases = [
        (
            Hub::Applications,
            Metric::AppsStartup,
            json!({"id": "a", "name": "Firefox", "command": "", "icon": "", "on": true}),
            [
                ("apps.set_startup", json!({"id": "a", "on": false})),
                ("apps.set_startup", json!({"id": "a", "on": true})),
            ],
            "“Starts at login” is on again for Firefox",
        ),
        (
            Hub::Network,
            Metric::NetworkVpns,
            json!({"id": "0a", "name": "Work", "kind": "VPN", "on": false}),
            [("network.vpn", json!({"id": "0a", "on": true})), ("network.vpn", json!({"id": "0a", "on": false}))],
            "“Connected” is off again for Work",
        ),
        (
            Hub::Hooks,
            Metric::HooksScripts,
            json!({"path": "font-set.d/show.sample", "name": "show", "event": "font-set", "on": false}),
            [
                ("hooks.set", json!({"path": "font-set.d/show.sample", "on": true})),
                ("hooks.set", json!({"path": "font-set.d/show", "on": false})),
            ],
            "“Runs” is off again for Show",
        ),
        (
            Hub::Hooks,
            Metric::HooksScripts,
            json!({"path": "theme-set", "name": "theme-set", "event": "theme-set", "on": true}),
            [
                ("hooks.set", json!({"path": "theme-set", "on": false})),
                ("hooks.set", json!({"path": "theme-set.sample", "on": true})),
            ],
            "“Runs” is on again for Theme set",
        ),
        (
            Hub::Services,
            Metric::ServicesUser,
            service(true),
            [
                ("services.disable", json!({"name": "a.service", "user": true})),
                ("services.enable", json!({"name": "a.service", "user": true})),
            ],
            "“Starts by itself” is on again for a",
        ),
    ];
    for (hub, table, row, [there, back], said) in cases {
        let mut rt = app(machine(hub), (1040.0, 1600.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.state.metrics.put(Metric::DisplaysNightLight, single(State::Ok, Value::Flag(true)));
        rt.state.metrics.set(Metric::DisplaysNightLight, Value::Flag(false));
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        rt.state.metrics.put(table, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap());
        rt.invalidate();
        settle(&mut rt);
        rt.state.metrics.unsent.clear();
        let list = format!("list {}", table.name());
        let all = rt.elements();
        let found = all.iter().find(|e| e.role == "switch" && e.path.contains(&list));
        let [x, y, w, h] = found.unwrap_or_else(|| panic!("no switch in {list}")).rect;
        rt.pointer_move(x + w - 20.0, y + h / 2.0);
        rt.pointer_down(x + w - 20.0, y + h / 2.0);
        rt.pointer_up(x + w - 20.0, y + h / 2.0);
        settle(&mut rt);
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": there.0, "value": there.1}));
        rt.state.metrics.answer(1_000_002, Ok(String::new()));

        let sent = |(key, value): &(&str, Json)| vec![(json!(key), value.clone())];
        rt.state.open(Hub::Power);
        assert_eq!(undo(&mut rt, false), sent(&back));
        rt.state.metrics.answer(1_000_003, Ok(String::new()));
        rt.state.tell(1.0);
        assert_eq!(rt.state.toasts.iter().map(|t| (t.hub, t.text.as_str())).collect::<Vec<_>>(), [(hub, said)]);
        assert_eq!(undo(&mut rt, true), sent(&there), "it can be made again");
        rt.state.metrics.answer(1_000_004, Ok(String::new()));
        rt.state.tell(1.0);
        assert_eq!(rt.state.toasts.len(), 1, "only how it is now: {:?}", rt.state.toasts);
        // One that fails is still to be taken back.
        assert_eq!(undo(&mut rt, false), sent(&back));
        rt.state.metrics.answer(1_000_005, Err("no".into()));
        assert_eq!(undo(&mut rt, false), sent(&back));
        rt.state.metrics.answer(1_000_006, Ok(String::new()));
        assert_eq!(undo(&mut rt, false), [(json!("displays.night_light"), json!(true))], "what was before it");
    }
}

/// The display of a workspace is chosen for good: one that is kept when empty stays so, what fails is
/// said in its row, and all of it can be taken back.
#[test]
fn a_workspace_moves_with_all_it_has() {
    let undo = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    let mut s = machine(Hub::Workspaces);
    let mut both = s.metrics.get(Metric::DisplaysConnected).clone();
    both.rows.truncate(1);
    let mut second = both.rows[0].clone();
    (second["name"], second["title"]) = (json!("DP-9"), json!("Desk"));
    both.rows.push(second);
    s.metrics.put(Metric::DisplaysConnected, both);
    let first = s.metrics.get(Metric::DisplaysConnected).rows[0]["name"].clone();
    let rule = json!({"workspace": "4", "display": first, "persistent": true, "removable": true});
    let rules = json!({"state": "ok", "at": 1, "rows": [rule]});
    s.metrics.put(Metric::WorkspacesRules, serde_json::from_value(rules).unwrap());
    let mut rt = app(s, (1040.0, 1400.0));
    rt.on_key = Some(atmos::ui::on_key);
    let assign = |display: &Json| {
        let value = json!({"workspace": "4", "display": display, "persistent": true});
        json!({"op": "actions.run", "key": "workspaces.assign", "value": value})
    };
    let release = json!({"op": "actions.run", "key": "workspaces.release", "value": {"workspace": "4"}});
    let choose = |rt: &mut Runtime<AppState>, option: &str| {
        press(rt, "list workspaces.rules 4 Display-trigger");
        press(rt, &format!("option-{option}"));
        settle(rt);
        asked(rt)
    };
    let mut answered = 0;
    let mut answer = |rt: &mut Runtime<AppState>, how: Result<String, String>| {
        answered += 1;
        rt.state.metrics.answer(1_000_000 + answered, how);
        rt.state.tell(1.0);
        rt.invalidate();
        settle(rt);
    };
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);

    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt);
    assert_eq!(asked(&mut rt), assign(&first));
    answer(&mut rt, Ok(String::new()));
    let said = rt.state.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>();
    assert!(said.len() == 1 && said[0].starts_with("Display of Workspace 4 is back to "), "{said:?}");

    assert_eq!(choose(&mut rt, "-"), release);
    answer(&mut rt, Err("Hyprland is busy".into()));
    assert!(says(&rt, "Hyprland is busy"), "{:?}", texts(&rt));
    // It is no news once something else was chosen.
    assert_eq!(choose(&mut rt, "DP-9"), assign(&json!("DP-9")));
    answer(&mut rt, Ok(String::new()));
    assert!(!says(&rt, "Hyprland is busy"));
    assert_eq!(choose(&mut rt, "-"), release);
    answer(&mut rt, Ok(String::new()));
    undo(&mut rt);
    assert_eq!(asked(&mut rt), assign(&first));
}

/// What a button adds further up doesn't push what is under the pointer or has the keyboard away, also at
/// the top of the page. What it does is taken back like the switch that it adds.
#[test]
fn a_page_stays_where_it_is_pressed() {
    let table =
        |rows: Vec<Json>| -> Reading { serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap() };
    let starts = |names: &[&str]| {
        let row = |name: &&str| json!({"id": name, "name": name, "command": "", "icon": "", "on": true});
        table(names.iter().map(row).collect())
    };
    let undo = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('z'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
        asked(rt)
    };
    for (scrolled, by_key) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut s = machine(Hub::Applications);
        s.metrics.put(Metric::AppsStartup, starts(&["Mail", "Tray"]));
        let row = |i: usize| json!({"id": format!("app{i:02}"), "name": format!("App {i:02}"), "comment": "", "source": "", "icon": "", "at_login": false});
        s.metrics.put(Metric::AppsInstalled, table((0..60).map(row).collect()));
        let mut rt = app(s, (1040.0, 700.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        if scrolled {
            rt.wheel(700.0, 400.0, -130.0);
            settle(&mut rt);
        }
        let button = "list apps.installed app02 button 0";
        let top = |rt: &Runtime<AppState>| rect_of(rt, &format!("/{button}"))[1];
        press(&mut rt, button);
        if by_key {
            rt.pointer_leave();
            key(&mut rt, Key::Tab);
            rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        }
        settle(&mut rt);
        let start =
            |on: bool| json!({"op": "actions.run", "key": "apps.set_startup", "value": {"id": "app02", "on": on}});
        assert_eq!(asked(&mut rt), start(true));
        rt.state.metrics.answer(1_000_001, Ok(String::new()));
        let before = top(&rt);
        rt.state.metrics.put(Metric::AppsStartup, starts(&["App 02", "Mail", "Tray"]));
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
            let now = top(&rt);
            assert!((now - before).abs() < 1.0, "scrolled {scrolled}, by key {by_key}: from {before} to {now}");
        }
        assert_eq!(undo(&mut rt), start(false));
    }
}

/// What stands below a list of its own section stays under the pointer too, as others come into reach.
#[test]
fn a_row_below_a_list_stays() {
    let cases = [
        (Metric::NetworkWifiNetworks, "network.wifi_join button", 0.0),
        (Metric::NetworkInterfaces, "network.address copy", -350.0),
    ];
    for (table, button, from) in cases {
        for (more, scrolled) in [(1, from), (3, from), (3, from - 100.0)] {
            let s = machine(Hub::Network);
            let mut reading = s.metrics.get(table).clone();
            let one = reading.rows[0].clone();
            for i in 0..more {
                let mut row = one.clone();
                row["name"] = json!(format!("new{i}"));
                reading.rows.push(row);
            }
            let mut rt = app(s, (1040.0, 760.0));
            rt.poll = Some(atmos::live::poll);
            settle(&mut rt);
            rt.wheel(700.0, 400.0, scrolled);
            settle(&mut rt);
            let (x, y) = rt.find(button).unwrap_or_else(|| panic!("no {button}"));
            rt.pointer_move(x, y);
            settle(&mut rt);
            assert!(rt.state.over_row.is_some(), "{button} is out of sight at {y}");
            rt.state.metrics.put(table, reading);
            for _ in 0..60 {
                rt.frame(1.0 / 60.0);
                let now = rt.find(button).unwrap().1;
                assert!((now - y).abs() < 1.0, "{button}, {more} more, scrolled {scrolled}: from {y} to {now}");
            }
        }
    }
}

/// A hook that is switched stays in its place and keeps the keyboard, though its file has another name then.
#[test]
fn a_hook_stays_where_it_is() {
    let mut rt = app(machine(Hub::Hooks), (1040.0, 900.0));
    let put = |rt: &mut Runtime<AppState>, files: [&str; 2]| {
        let row = |file: &&str| {
            let name = file.trim_end_matches(".sample");
            json!({"path": file, "name": name, "event": "theme-set", "on": name == *file})
        };
        let rows: Vec<_> = files.iter().map(row).collect();
        rt.state
            .metrics
            .put(Metric::HooksScripts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        rt.invalidate();
        settle(rt);
        let all = rt.elements();
        let switches = all.iter().filter(|e| e.role == "switch" && e.path.contains("list hooks.scripts"));
        switches.map(|e| (e.key.clone(), e.rect, e.focused)).collect::<Vec<_>>()
    };
    let plain = put(&mut rt, ["one.sample", "two"]);
    assert_eq!(plain.len(), 2);
    for _ in 0..40 {
        key(&mut rt, Key::Tab);
        if rt.elements().iter().any(|e| e.focused && e.role == "switch" && e.path.contains("list hooks.scripts")) {
            break;
        }
    }
    let before = put(&mut rt, ["one.sample", "two"]);
    assert!(before[0].2, "the first switch has the keyboard");
    assert_eq!(put(&mut rt, ["one", "two"]), before);
    // Both files of one hook are two rows.
    assert_eq!(put(&mut rt, ["one", "one.sample"]).len(), 2);
}

/// A letter opens the menu that has the focus where it leads. What follows goes on with the word, and
/// only Enter chooses.
#[test]
fn a_menu_opens_where_typing_leads() {
    let trigger = "system.timezone-trigger";
    let few: Vec<_> = ["Alpha", "Beta", "Bravo", "Bronze", "Charlie", "Delta"].map(String::from).into();
    let many: Vec<_> = (0..40).map(|i| format!("Zone {i}")).chain(["Harbour".into()]).collect();
    let at = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        all.iter().find(|e| e.focused).map(|e| e.path.rsplit('/').next().unwrap().to_string()).unwrap_or_default()
    };
    let on_trigger = |names: &[String], now: &str| {
        let mut rt = app(choices(names, now), (1040.0, 1200.0));
        rt.on_key = Some(atmos::ui::on_key);
        while at(&rt) != trigger {
            key(&mut rt, Key::Tab);
        }
        rt
    };
    let lit = |rt: &Runtime<AppState>| {
        let all = rt.elements();
        let of = all.iter().filter(|e| e.role == "option" && e.fill.a > 0.0 && !e.exiting);
        of.map(|e| e.path.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    for (typed, to) in [("d", "Delta"), ("b", "Beta"), ("br", "Bravo"), ("bro", "Bronze"), ("bb", "Bravo")] {
        let mut rt = on_trigger(&few, "Charlie");
        for letter in typed.chars() {
            key(&mut rt, Key::Text(letter.to_string()));
        }
        settle(&mut rt);
        assert_eq!(at(&rt), format!("option-{to}"), "{typed}");
        assert_eq!(lit(&rt), [format!("option-{to}")], "{typed}");
        assert!(rt.state.metrics.unsent.is_empty(), "{typed} chose it");
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(asked(&mut rt)["value"], to);
        assert_eq!(at(&rt), trigger, "{typed}: the focus is lost");
    }
    // The arrows go on from there.
    let mut rt = on_trigger(&few, "Charlie");
    key(&mut rt, Key::Text("b".into()));
    key(&mut rt, Key::Text("r".into()));
    key(&mut rt, Key::Down);
    settle(&mut rt);
    assert_eq!(at(&rt), "option-Bronze");
    assert!(!lit(&rt).contains(&"option-Bravo".into()), "two are lit");
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert_eq!(at(&rt), trigger);
    // Nothing begins like that, and the slash is for the search of all settings.
    for typed in ["x", "/"] {
        let mut rt = on_trigger(&few, "Charlie");
        key(&mut rt, Key::Text(typed.into()));
        assert!(rt.state.overlay.is_none(), "{typed}");
        assert_eq!(rt.state.search_open, typed == "/");
    }
    // A long one is searched.
    let mut rt = on_trigger(&many, "Zone 3");
    key(&mut rt, Key::Text("h".into()));
    key(&mut rt, Key::Text("a".into()));
    settle(&mut rt);
    assert_eq!(rt.state.typed("menu-find"), "ha");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&mut rt)["value"], "Harbour");
}

/// Numbers that are compared stand below each other, also where a program can't be ended.
#[test]
fn numbers_of_a_list_line_up() {
    let process = |pid: &str, own: bool, cpu: f64, memory: f64| json!({"pid": pid, "name": "some-program-with-a-long-name", "user": "me", "own": own, "cpu": cpu, "memory": memory, "parts": 1, "app": "", "icon": ""});
    let rows =
        [process("7", true, 1234.5, 999.0 * 1048576.0), process("8", false, 0.0, 0.0), process("9", true, 12.5, 1.5e9)];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    for width in [560.0, 760.0, 1040.0] {
        let mut s = machine(Hub::Sentinel);
        s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table.clone()).unwrap());
        let rt = app(s, (width, 3000.0));
        let all = rt.elements();
        let ends = |text: &str| {
            let of =
                all.iter().find(|e| e.text.as_deref() == Some(text)).unwrap_or_else(|| panic!("{width}: no {text}"));
            of.rect[0] + of.rect[2]
        };
        for column in [["1234.5%", "0.0%", "12.5%"], ["999 MB", "0 B", "1.4 GB"]] {
            let ends = column.map(ends);
            assert!(ends.iter().all(|x| (x - ends[0]).abs() < 0.1), "{width}: {column:?} end at {ends:?}");
        }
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
        assert!(all.iter().any(|t| t == "Keep the displays like this?"), "{all:?}");
        let change = all.iter().find(|t| t.contains(" → ")).expect("it says what changes");
        assert!(change.contains(" left of ") && !change.contains("1440x0"), "{change}");
    }
}

/// A service that can't be switched on has its buttons where others have theirs, not where their switch is.
#[test]
fn buttons_stand_before_the_place_of_a_switch() {
    for (width, table) in [(560.0, "services.user"), (560.0, "services.system"), (1040.0, "services.user")] {
        let rt = app(machine(Hub::Services), (width, 2000.0));
        let all = rt.elements();
        // Where the last button of each row ends.
        let mut ends = std::collections::BTreeMap::new();
        for e in &all {
            let Some((row, _)) = e.key.as_deref().and_then(|key| key.split_once(" button ")) else { continue };
            if row.starts_with(&format!("list {table}")) {
                let end = ends.entry(row.to_string()).or_insert(0.0_f32);
                *end = end.max(e.rect[0] + e.rect[2]);
            }
        }
        let first = *ends.values().next().expect("there are services");
        assert!(ends.len() >= 3 && ends.values().all(|x| (x - first).abs() < 0.1), "{width}: {ends:?}");
    }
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
    assert_eq!(found(&mut s, "firefox"), ["*Firefox"]);
    assert_eq!(found(&mut s, "firefx"), ["*Firefox"]);
    assert_eq!(found(&mut s, "fierfox"), ["*Firefox"]);
    assert_eq!(found(&mut s, "catpuccin"), ["*Catppuccin Latte"]);
    assert_eq!(found(&mut s, "firefox browser"), ["Browser", "*Firefox"]);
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

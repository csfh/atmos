//! What the results say.

use crate::{app, key, machine, press, reading, rect_of, settle, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

#[test]
fn search_opens_pages_and_settings() {
    for width in [1040.0, 600.0] {
        let mut rt = app(AppState::default(), (width, 720.0));
        press(&mut rt, if width < 760.0 { "search-open" } else { "search" });
        assert!(rt.state.search.field.focused, "at {width}");
        write(&mut rt, "blueto");
        assert!(rt.find("nav-bluetooth").is_some());
        assert!(rt.find("nav-home").is_none());
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, Hub::Bluetooth);
        assert!(rt.state.search.query.is_empty());
    }

    let mut rt = app(AppState::default(), (1040.0, 720.0));
    press(&mut rt, "search");
    write(&mut rt, "caps lock");
    press(&mut rt, "found-input-input.caps_lock");
    assert_eq!((rt.state.active_hub, rt.state.arrival.sought.as_deref()), (Hub::Input, Some("input.caps_lock")));
    assert_eq!(rt.state.scroll.to.as_deref(), Some("input.caps_lock"));
    assert!(rt.find("input.caps_lock").is_some());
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

/// All keys of a shortcut can be read in the sidebar, and a single one says that it is a key.
#[test]
fn a_shortcut_found_shows_all_its_keys() {
    let row = |keys: &str, does: &str| json!({"id": keys, "keys": keys, "does": does, "also": []});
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
        let app = |name| json!({"id": name, "name": name, "comment": "", "source": "", "icon": "", "at_login": false, "command": ""});
        let rows = names.iter().map(app).collect();
        s.metrics.put(Metric::AppsInstalled, Reading { rows, ..reading(State::Ok, []) });
    };
    let found = |s: &mut AppState, query: &str| {
        s.search.query = query.into();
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

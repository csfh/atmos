//! Lists: finding, sorting, and rows that stay where they are.

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use super::{
    announced, app, asked, frames, key, machine, plain, press, reading, rect_of, settle, spoken, text_size, texts,
    write,
};
use atmos::metrics::{Metric, Reading, State};
use atmos::state::{Landing, Ringed};
use atmos::{AppState, Hub, view};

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
    // Only a network that is saved has a menu, and the others keep the room for its button.
    let ends: Vec<_> = all
        .iter()
        .filter(|e| e.path.contains("list network.wifi_networks") && e.path.contains(" button "))
        .filter(|e| e.text.as_deref().is_some_and(|text| ["Connect", "Disconnect"].contains(&text)))
        .map(|e| e.rect[0] + e.rect[2])
        .collect();
    assert!(ends.len() > 2 && ends.iter().all(|x| (x - ends[0]).abs() < 1.0), "{ends:?}");
    let (edge, more) = (end("/network.address value"), end("/list network.wifi_networks Home: attic more/icon"));
    assert!((edge - more).abs() < 2.0, "the dots end at {more}, the values at {edge}");

    let rt = app(machine(Hub::Bluetooth), (1040.0, 2000.0));
    let all = rt.elements();
    let pair = all.iter().find(|e| e.text.as_deref() == Some("Pair")).unwrap().rect;
    let scan = all.iter().find(|e| e.path.ends_with("/bluetooth.scan button")).unwrap().rect;
    assert!((pair[0] + pair[2] - scan[0] - scan[2]).abs() < 1.0, "{pair:?}, {scan:?}");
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
    assert!(texts(&rt).contains(&format!("Show all {ALL} packages")));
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
    let row = |i| json!({"name": format!("NAME_{i}"), "value": "over there", "mine": false, "secret": false});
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

/// A row that is found by what is cut off under its name shows that part. All others look as they do without a
/// search.
#[test]
fn a_list_shows_the_passage_that_was_found() {
    let about = "Takes the colors of a wallpaper and makes a theme of them for every program that is there to be seen";
    let mut s = machine(Hub::Software);
    let row =
        |i: i32| json!({"name": format!("pack-{i}"), "version": "1.0", "size": 9e6, "source": "extra", "about": about});
    let table = json!({"state": "ok", "at": 1, "rows": (0..12).map(row).collect::<Vec<_>>()});
    s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (560.0, 3000.0));
    let line = |rt: &Runtime<AppState>| {
        let hint = rt.elements().into_iter().find(|e| e.path.ends_with("software.packages pack-3 hint")).unwrap();
        (plain(&hint.text.unwrap()), hint.rect[2])
    };
    let (usual, _) = line(&rt);
    assert!(usual.starts_with("Takes the") && usual.ends_with('…'), "{usual}");
    for (query, sees) in [("colors", None), ("pack", None), ("program", Some("program")), ("pack seen", Some("seen"))] {
        rt.state.field("list software.packages").text = query.into();
        rt.invalidate();
        settle(&mut rt);
        let (shown, room) = line(&rt);
        let Some(sees) = sees else {
            assert_eq!(shown, usual, "{query}");
            continue;
        };
        assert!(shown.starts_with('…') && shown.contains(sees), "{query}: {shown}");
        assert!(about.contains(shown.trim_matches('…')), "{query}: {shown}");
        assert!(rune::text::advance(&shown, atmos::theme::type_::HINT) <= room, "{query}: {shown}");
    }
    // A name that is itself cut off in its middle shows nothing for sure.
    let name = "a-package-with-a-rather-long-name-of-which-program-is-a-part-and-much-more";
    let row = |i: i32| json!({"name": format!("{name}-{i}"), "version": "1.0", "size": 9e6, "source": "extra", "about": about});
    let table = json!({"state": "ok", "at": 1, "rows": (0..12).map(row).collect::<Vec<_>>()});
    rt.state.metrics.put(Metric::SoftwarePackages, serde_json::from_value(table).unwrap());
    rt.state.field("list software.packages").text = "program".into();
    rt.invalidate();
    settle(&mut rt);
    let hint = rt.elements().into_iter().find(|e| e.path.ends_with(&format!("{name}-3 hint"))).unwrap();
    assert!(plain(&hint.text.unwrap()).contains("program"));
}

/// A passage begins and ends with whole words, or folders of a path, and says where something is left out.
#[test]
fn a_passage_is_made_of_whole_words() {
    let font = atmos::theme::type_::HINT;
    let within = |detail: &str, seen: &[&str], query: &str, as_wide_as: &str| {
        atmos::ui::kit::passage(detail, seen, query, rune::text::advance(as_wide_as, font), font)
    };
    let about = "Reads the sensors, fans, and drives of this machine";
    assert_eq!(within(about, &[], "drives", "…fans, and drives…").as_deref(), Some("…fans, and drives…"));
    assert_eq!(within(about, &[], "sensors", "Reads the sensors…").as_deref(), Some("Reads the sensors…"));
    assert_eq!(within(about, &[], "machine", "…of this machine").as_deref(), Some("…of this machine"));
    let path = "/usr/share/applications/deeply/within/file.desktop";
    assert_eq!(within(path, &[], "deep", "…/deeply/within…").as_deref(), Some("…/deeply/within…"));
    // What is to be seen elsewhere needs no passage, nor does what isn't there.
    assert_eq!(within(about, &["Drives"], "drives", "…"), None);
    assert_eq!(within(about, &[], "nowhere", "…"), None);
    assert_eq!(within(about, &[], "", "…"), None);
    // A word that is too long begins where it was found. Letters of several bytes are no trouble.
    assert_eq!(within("überlängenträger", &[], "träger", "…t").as_deref(), Some("…träger"));
}

/// A list too short to be searched has no marks, though a link to one of its rows brings the name along.
#[test]
fn a_short_list_marks_nothing() {
    let colors = |typed: &str| {
        let mut s = machine(Hub::Services);
        s.field("list services.user").text = typed.into();
        let rt = app(s, (1040.0, 900.0));
        let [x, y, w, h] = rect_of(&rt, "/list services.user usr-bad.service label");
        let within = |r: &[f32; 4]| r[0] >= x - 2.0 && r[0] < x + w && r[1] >= y - 4.0 && r[1] + r[3] <= y + h + 4.0;
        rt.instances.iter().filter(|i| within(&i.rect)).map(|i| i.fill).collect::<Vec<_>>()
    };
    let plain = colors("");
    assert!(plain.len() > 4);
    assert_eq!(colors("usr-bad"), plain);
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

    let row = |i| json!({"id": format!("row-{i}"), "does": format!("Something {i}"), "keys": format!("Super + F{i}"), "also": ""});
    let mut rt = show(Hub::Keybindings, Metric::KeysShortcuts, (0..12).map(row).collect());
    let caps = |rt: &Runtime<AppState>, row: &str| {
        [0, 1].map(|i| letters(rt, &format!("{row}/control/keys/shortcut-0/cap-{i}/name")))
    };
    let told = |rt: &Runtime<AppState>| texts(rt).iter().any(|t| t.contains("search for its keys"));
    assert!(told(&rt), "nobody would think of it");
    let few = show(Hub::Keybindings, Metric::KeysShortcuts, (0..5).map(row).collect());
    assert!(!told(&few), "there is no search");
    let plain = caps(&rt, "row-7");
    assert_eq!(plain.each_ref().map(Vec::len), [5, 2]);
    press(&mut rt, "list keys.shortcuts");
    write(&mut rt, "super+f7");
    settle(&mut rt);
    assert!(texts(&rt).contains(&"1 of 29".into()));
    let found = caps(&rt, "row-7");
    assert!(found.iter().zip(&plain).all(|(now, was)| now.iter().zip(was).all(|(now, was)| now != was)));
    // Keys that nothing has are free, which is what most want to know.
    for (query, says) in
        [("win+shift f7", "No desktop shortcut uses Super + Shift + F7"), ("nope", "Nothing matches “nope”")]
    {
        press(&mut rt, "clear");
        write(&mut rt, query);
        settle(&mut rt);
        assert!(texts(&rt).contains(&says.into()), "{query}: {:?}", texts(&rt));
        assert_eq!(announced(&rt), [says]);
    }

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

/// Every search can be taken back with its cross, and goes on in the same field. A list says how much
/// it found, and what it was that nothing matched.
#[test]
fn a_search_can_be_taken_back() {
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).contains(&what.into());
    let mut s = machine(Hub::Environment);
    let rows: Vec<_> =
        (0..12).map(|i| json!({"name": format!("VAR_{i}"), "value": "x", "mine": false, "secret": false})).collect();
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
    let end = |of: &str| {
        let [x, _, w, _] = rect_of(&rt, of);
        x + w
    };
    assert!((end("clear-search/label") - (end("no match") - atmos::ui::kit::ROW_PAD)).abs() < 1.0);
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
    for name in ["End: firefox, Process 7", "End: firefox, Process 8", "Force quit: firefox, Process 8", "End: waybar"]
    {
        assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{name}");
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
    // A debug build looks now and then whether what follows the pointer by itself is right.
    rt.check_live_only(false);
    settle(&mut rt);

    let first = rt.elements().into_iter().find(|e| e.path.ends_with("package-1 hint")).unwrap().rect;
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

    // Nor while the menu of a row is open, which offers to end it. The pointer is on the menu then.
    let [x, y, w, h] = rect_of(&rt, "two label");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    rt.secondary_down(x + w / 2.0, y + h / 2.0);
    rt.secondary_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    let (x, y) = rt.find("offer-0").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    let before = order(&rt, &["two", "three"]);
    read(&mut rt, reading(4, &[("two", 20.0), ("three", 5.0)]));
    read(&mut rt, reading(5, &[("three", 20.0), ("two", 5.0)]));
    read(&mut rt, reading(6, &[("two", 20.0), ("three", 5.0)]));
    assert_eq!(order(&rt, &["two", "three"]), before);
    press(&mut rt, "edit-scrim");
    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert_eq!(order(&rt, &["two", "three"]), ["two", "three"]);
}

/// On their way to other places rows would lie over each other, and the window would draw all the while.
#[test]
fn rows_change_places_at_once() {
    let reading = |at: usize| {
        let mut all: Vec<_> = (0..40).map(|i| (i, (i * 7 + at * 11) % 40)).collect();
        all.sort_by_key(|(_, busy)| std::cmp::Reverse(*busy));
        let row = |(i, busy)| json!({"pid": format!("p{i}"), "name": format!("p{i}"), "user": "me", "cpu": busy, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let rows: Vec<_> = all.into_iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": rows})).unwrap()
    };
    let mut s = machine(Hub::Sentinel);
    s.metrics.put(Metric::SystemProcesses, reading(1));
    let mut rt = app(s, (1040.0, 2600.0));
    let order = |rt: &Runtime<AppState>| {
        let mut all: Vec<_> = rt.elements().into_iter().filter(|e| e.path.ends_with(" label")).collect();
        all.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
        all.into_iter().filter_map(|e| e.text).collect::<Vec<_>>()
    };
    let before = order(&rt);
    rt.update(move |s, tx| {
        s.metrics.put(Metric::SystemProcesses, reading(2));
        tx.animated();
    });
    assert!(frames(&mut rt) <= 1, "they are on their way");
    assert_ne!(order(&rt), before);

    // In any list, one that gets longer or shorter is as long as its card in every frame.
    let mut rt = app(rt.state, (1040.0, 2600.0));
    let fits = |rt: &mut Runtime<AppState>| {
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
            let [_, y, _, h] = rect_of(rt, "list system.processes rows");
            let card = rt.elements().into_iter().find(|e| e.path.ends_with("section-1/body/card-0")).unwrap().rect;
            assert!(y + h <= card[1] + card[3], "{} is below the card", y + h);
        }
        rect_of(rt, "list system.processes rows")[3]
    };
    let short = fits(&mut rt);
    let (x, y) = rt.find("list system.processes more").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert!(fits(&mut rt) > short * 1.9);
    let (x, y) = rt.find("list system.processes").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    "p39".chars().for_each(|c| key(&mut rt, Key::Text(c.into())));
    let one = fits(&mut rt);
    assert!(one < short / 10.0, "{one}");
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    assert!(fits(&mut rt) > short * 1.9);
}

/// The first reading of a page is of a quarter of a second, so its order isn't kept.
#[test]
fn programs_find_their_order_at_the_second_reading() {
    let reading = |at: u64, busy: [f64; 3]| {
        let row = |(name, cpu)| json!({"pid": name, "name": name, "user": "me", "cpu": cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        // As atmosd sends them, the busiest first.
        let mut all: Vec<_> = ["one", "two", "three"].into_iter().zip(busy).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        let rows: Vec<_> = all.into_iter().map(row).collect();
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": rows})).unwrap()
    };
    let order = |rt: &Runtime<AppState>| {
        let mut all = ["one", "two", "three"].map(|n| (rect_of(rt, &format!("{n} label"))[1], n));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.map(|(_, name)| name)
    };
    for keys in [false, true] {
        let mut s = machine(Hub::Monitor);
        s.metrics.put(Metric::SystemProcesses, reading(1, [9.0, 5.0, 1.0]));
        let mut rt = app(s, (1040.0, 6000.0));
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let [x, y, w, h] = rect_of(&rt, "two label");
        rt.pointer_move(x + w / 2.0, y + h / 2.0);
        settle(&mut rt);
        if keys {
            rt.state.reach(Some("list system.processes two"));
            assert!(rt.state.reached.is_some());
        }
        let mut read = |at, busy| {
            rt.state.metrics.put(Metric::SystemProcesses, reading(at, busy));
            rt.invalidate();
            settle(&mut rt);
            order(&rt)
        };
        let second = read(2, [1.0, 5.0, 9.0]);
        assert_eq!(second, if keys { ["one", "two", "three"] } else { ["three", "two", "one"] });
        // From then on they stay.
        assert_eq!(read(3, [9.0, 5.0, 1.0]), second);
        assert_eq!(read(4, [5.0, 9.0, 1.0]), second);
    }
}

/// A pointer that only happens to be where a page opens holds no rows, and neither do programs stay in an old order
/// under one that rests. As it moves, they stay.
#[test]
fn a_resting_pointer_holds_no_order() {
    let reading = |at: u64, busy: [f64; 2]| {
        let row = |(name, cpu)| json!({"pid": name, "name": name, "user": "me", "cpu": cpu, "memory": 1024, "own": true, "parts": 1, "app": "", "icon": ""});
        let mut all: Vec<_> = ["one", "two"].into_iter().zip(busy).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        serde_json::from_value(json!({"state": "ok", "at": at, "rows": all.into_iter().map(row).collect::<Vec<_>>()}))
            .unwrap()
    };
    let mut s = machine(Hub::Monitor);
    s.metrics.put(Metric::SystemProcesses, reading(1, [9.0, 5.0]));
    let mut rt = app(s, (1040.0, 6000.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let [x, y, w, h] = rect_of(&rt, "two label");
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    // The window has only now come under it.
    rt.state.pointer_at = None;
    rt.pointer_move(x, y);
    settle(&mut rt);
    let mut at = 1;
    let mut one_first = |rt: &mut Runtime<AppState>, busy| {
        at += 1;
        rt.state.metrics.put(Metric::SystemProcesses, reading(at, busy));
        rt.invalidate();
        settle(rt);
        rect_of(rt, "one label")[1] < rect_of(rt, "two label")[1]
    };
    assert!(rt.state.over.is_some());
    let busiest = [[1.0, 9.0], [9.0, 1.0], [1.0, 9.0], [9.0, 1.0]];
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [false, true, false, true]);
    // Now it aims.
    rt.pointer_move(x + 3.0, y);
    settle(&mut rt);
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [true; 4]);
    // And rests.
    let before = std::time::Instant::now() - std::time::Duration::from_secs(11);
    rt.state.stirred.set(Some(before));
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [false, true, false, true]);
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(busiest.map(|busy| one_first(&mut rt, busy)), [true; 4]);
    // Another page begins anew.
    rt.state.open(Hub::Sentinel);
    assert!(rt.state.stirred.get().is_none());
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
    s.stirred.set(Some(std::time::Instant::now()));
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
    // The heading of a column does it, and says so.
    let headings = |rt: &Runtime<AppState>| {
        let names = spoken(rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect::<Vec<_>>();
        names.into_iter().filter(|name| name.to_lowercase().contains("sort")).collect::<Vec<_>>()
    };
    assert_eq!(headings(&rt), ["Programs sorted by Processor", "Sort programs by Memory"]);
    press(&mut rt, "list system.processes order-Memory");
    assert_eq!(headings(&rt), ["Sort programs by Processor", "Programs sorted by Memory"]);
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
    let variable = |name: &str| json!({"name": name, "value": "1", "mine": true, "secret": false});
    let variables = ["A", "B", "C"].map(variable);
    for (gone, then) in [("A", "Change: B"), ("B", "Change: C"), ("C", "Change: B")] {
        let button = format!("list environment.variables {gone} › Remove");
        let next = remove(Hub::Environment, Metric::EnvironmentVariables, &variables, &button, gone);
        assert_eq!((gone, next.as_deref()), (gone, Some(then)));
    }
    // Without another, it is the page.
    let button = "list environment.variables A › Remove";
    let next = remove(Hub::Environment, Metric::EnvironmentVariables, &variables[..1], button, "A");
    assert_eq!(next.as_deref(), Some("Add a variable"));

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

/// A key may be let go before what it opened was read. Then the first control of the row is told from its
/// key, and never another than has the focus.
#[test]
fn the_first_control_of_a_row_is_known() {
    use atmos::pages::{Found, Item};
    let mut rt = app(crate::unread(Hub::Home, AppState::default().prefs), (1040.0, 700.0));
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

/// What stands below a list of its own section stays under the pointer too, as others come into reach.
#[test]
fn a_row_below_a_list_stays() {
    let (table, button) = (Metric::NetworkWifiNetworks, "network.wifi_join button");
    // The list in full, its beginning out of sight, and nearly all of it.
    for scrolled in [0.0, -100.0, -200.0, -300.0] {
        for more in [1, 3] {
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

/// Numbers that are compared stand below each other, also where a program can't be ended.
#[test]
fn numbers_of_a_list_line_up() {
    let process = |pid: &str, own: bool, cpu: f64, memory: f64| json!({"pid": pid, "name": "some-program-with-a-long-name", "user": "me", "own": own, "cpu": cpu, "memory": memory, "parts": 1, "app": "", "icon": ""});
    // Nothing tells the memory of the last, which is the kernel.
    let rows = [
        process("7", true, 1234.5, 999.0 * 1048576.0),
        process("8", false, 0.0, 7.0),
        process("9", true, 12.5, 1.5e9),
        process("2", false, 8.5, 0.0),
    ];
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
        assert!(!all.iter().any(|e| e.text.as_deref() == Some("0 B")), "{width}");
        for column in [&["1234%", "0.0%", "12.5%", "8.5%"][..], &["999 MB", "7 B", "1.4 GB"]] {
            let ends: Vec<f32> = column.iter().map(|text| ends(text)).collect();
            assert!(ends.iter().all(|x| (x - ends[0]).abs() < 0.1), "{width}: {column:?} end at {ends:?}");
        }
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

/// "Show all" goes once it is pressed. The keyboard goes on with the first of what it brings, rather than
/// at the top of the window.
#[test]
fn show_all_leads_on_to_what_it_shows() {
    let focused = |rt: &Runtime<AppState>| {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).map(|key| key.to_string()).unwrap_or_default()
    };
    let packages = |s: &mut AppState| {
        let row =
            |i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"});
        let rows: Vec<_> = (0..90).map(row).collect();
        let packages = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwarePackages, serde_json::from_value(packages).unwrap());
    };
    let themes = |s: &mut AppState| {
        let mut themes = s.metrics.get(Metric::AppearanceThemes).clone();
        let more = (0..20).map(|i| {
            let mut theme = themes.rows[0].clone();
            theme["slug"] = json!(format!("theme-{i}"));
            theme["name"] = json!(format!("Theme {i}"));
            theme
        });
        let more: Vec<_> = more.collect();
        themes.rows.extend(more);
        s.metrics.put(Metric::AppearanceThemes, themes);
    };
    let wallpapers = |s: &mut AppState| {
        let mut all = s.metrics.get(Metric::AppearanceWallpapers).clone();
        let more = (0..20).map(|i| {
            let mut one = all.rows[0].clone();
            one["file"] = json!(format!("/walls/{i}.png"));
            one["name"] = json!(format!("Wall {i}"));
            one
        });
        let more: Vec<_> = more.collect();
        all.rows.extend(more);
        s.metrics.put(Metric::AppearanceWallpapers, all);
    };
    type Fill<'a> = &'a dyn Fn(&mut AppState);
    let cases: [(Hub, &str, Fill); 3] = [
        (Hub::Software, "list software.packages more", &packages),
        (Hub::Appearance, "themes more", &themes),
        (Hub::Appearance, "wallpapers more", &wallpapers),
    ];
    for (hub, more, fill) in cases {
        for by in [Key::Enter, Key::Text(" ".into())] {
            let mut s = machine(hub);
            fill(&mut s);
            let mut rt = app(s, (1040.0, 700.0));
            rt.on_key = Some(atmos::ui::on_key);
            rt.poll = Some(atmos::live::poll);
            for _ in 0..60 {
                if focused(&rt) == more {
                    break;
                }
                key(&mut rt, Key::Tab);
                settle(&mut rt);
            }
            assert_eq!(focused(&rt), more);
            let had: Vec<_> = rt.elements().into_iter().map(|e| e.path).collect();
            key(&mut rt, by.clone());
            settle(&mut rt);
            let on = rt.elements().into_iter().find(|e| e.focused).unwrap_or_else(|| panic!("{more}: nothing has it"));
            assert!(!had.contains(&on.path), "{more}: {} was there", on.path);
            // It is in the window.
            assert!(on.rect[1] >= 0.0 && on.rect[1] + on.rect[3] <= 700.0, "{more}: {on:?}");

            // Under all of them they can go again. The button stays where it is, and the keyboard on it.
            let fewer = more.replace(" more", " fewer");
            let by_key = by == Key::Enter;
            let at = |rt: &Runtime<AppState>, key: &str| rt.find(key).unwrap().1;
            rt.wheel(600.0, 500.0, -100_000.0);
            rt.wheel(600.0, 500.0, 100_000.0);
            for _ in 0..200 {
                if rt.find(&fewer).is_some_and(|(_, y)| y < 690.0) {
                    break;
                }
                rt.wheel(600.0, 500.0, -300.0);
                settle(&mut rt);
            }
            let (y, long) = (at(&rt, &fewer), rt.state.scrolled.get()[1]);
            assert!((60.0..690.0).contains(&y), "{fewer} is at {y}");
            if by_key {
                for _ in 0..200 {
                    if focused(&rt) == fewer {
                        break;
                    }
                    key(&mut rt, Key::Tab);
                    settle(&mut rt);
                }
            }
            // Once the page has come to rest.
            (0..120).for_each(|_| _ = rt.frame(1.0 / 60.0));
            let y = at(&rt, &fewer);
            if by_key {
                key(&mut rt, Key::Enter)
            } else {
                press(&mut rt, &fewer)
            }
            rt.frame(1.0 / 60.0);
            // They are gone at once, rather than fade out over what stays.
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some(&fewer)), "{fewer} lingers");
            settle(&mut rt);
            settle(&mut rt);
            assert!(rt.find(&fewer).is_none() && rt.state.scrolled.get()[1] < long, "{fewer}");
            // Unless that is above the top of the page.
            let [scrolled, _] = rt.state.scrolled.get();
            let went = at(&rt, more) - y;
            assert!(went.abs() < 2.0 || scrolled == 0.0 && went < 0.0, "{more} went from {y} by {went}");
            assert_eq!(focused(&rt), more);
            press(&mut rt, more);
            settle(&mut rt);
            assert!(rt.find(more).is_none() && rt.elements().iter().any(|e| e.key.as_deref() == Some(&fewer)));
        }
    }
}

/// Where a disk is and what is on it is told in whole parts, as many as there is room for. The rest
/// is told by its tooltip, and to who listens.
#[test]
fn a_disk_is_told_in_whole_parts() {
    let whole = "/run/media/user/My stick · Not encrypted · /dev/sda1 · exfat";
    let mut counts = Vec::new();
    for width in [560.0, 700.0, 1040.0] {
        let mut s = machine(Hub::Disks);
        let rows = vec![
            json!({"path": "/run/media/user/My stick", "device": "/dev/sda1", "kind": "exfat", "size": 9e11, "used": 1e11, "free": 8e11, "encrypted": false}),
        ];
        s.metrics.put(Metric::DisksMounted, Reading { rows, ..reading(State::Ok, []) });
        let mut rt = app(s, (width, 900.0));
        let line = rt.elements().into_iter().find(|e| e.path.ends_with("My stick hint")).expect("no line");
        let words = line.text.clone().unwrap();
        assert!(whole.starts_with(&words), "{words}");
        let needs = rune::text::advance(&words, atmos::theme::type_::HINT);
        // The first part is there even if it has to be cut off.
        let fits = needs <= line.rect[2] + 0.5 || !words.contains(" · ");
        assert!(fits, "{width}: “{words}” needs {needs} of {}", line.rect[2]);
        assert!(rt.accessibility_json().to_string().contains(whole), "{width}");
        counts.push(words.split(" · ").count());
        if words != whole {
            rt.pointer_move(line.rect[0] + 5.0, line.rect[1] + 5.0);
            settle(&mut rt);
            assert!(rt.elements().iter().any(|e| e.path.contains("/tip/") && e.text.as_deref() == Some(whole)));
        }
    }
    assert!(counts[0] < 4 && counts[2] == 4, "{counts:?}");
}

/// Ctrl+F searches the long list that is looked at, as in any other app, then the one after it. A page
/// without one has the search of the sidebar.
#[test]
fn ctrl_f_searches_the_list_of_the_page() {
    let find = |rt: &mut Runtime<AppState>| {
        rt.key(KeyEvent { key: Key::Command('f'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
        settle(rt);
    };
    let services = |count: usize| {
        let row = |i: usize| json!({"name": format!("unit-{i:02}.service"), "about": "", "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true});
        Reading { rows: (0..count).map(row).collect(), ..reading(State::Ok, []) }
    };
    let (user, system) = ("list services.user", "list services.system");
    let focused = |rt: &Runtime<AppState>| {
        let fields = rt.state.fields.iter().filter(|(_, edit)| edit.focused).map(|(key, _)| key.clone());
        (fields.collect::<Vec<_>>(), rt.state.search.focused)
    };
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, services(20));
    s.metrics.put(Metric::ServicesSystem, services(20));
    let mut rt = app(s, (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    // It says so itself, until it is typed in.
    let told = |rt: &Runtime<AppState>| {
        let caps = rt.elements().into_iter().filter(|e| e.path.ends_with("/keys/F")).map(|e| e.path);
        caps.map(|path| path.contains(user)).collect::<Vec<_>>()
    };
    assert_eq!(told(&rt), [true], "only the first");
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![user.into()], false));
    assert_eq!(rt.state.scrolled.get()[0], 0.0, "what is in sight stays where it is");
    assert!(told(&rt).is_empty());
    write(&mut rt, "unit-1");
    assert_eq!(rt.state.typed(user), "unit-1");
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![system.into()], false));
    let field = rect_of(&rt, "/list services.system");
    assert!(field[1] > 48.0 && field[1] + field[3] < 700.0, "it is in sight: {field:?}");
    // So is some of what it finds.
    let fourth = rect_of(&rt, "/list services.system unit-03.service");
    assert!(fourth[1] + fourth[3] < 700.0, "{fourth:?}");
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![], true));
    key(&mut rt, Key::Escape);
    settle(&mut rt);

    // The page isn't at its start any more.
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![system.into()], false));
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    key(&mut rt, Key::Home);
    settle(&mut rt);
    settle(&mut rt);
    assert_eq!(rt.state.scrolled.get()[0], 0.0);

    // What was typed is there to be replaced.
    find(&mut rt);
    write(&mut rt, "x");
    assert_eq!(rt.state.typed(user), "x");

    // Where there is no room for both, the search is in sight.
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, services(20));
    s.metrics.put(Metric::ServicesSystem, services(20));
    let mut rt = app(s, (560.0, 300.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    find(&mut rt);
    find(&mut rt);
    let field = rect_of(&rt, "/list services.system");
    assert!(field[1] > 48.0 && field[1] + field[3] < 300.0, "{field:?}");

    // Too short to be searched.
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, services(3));
    s.metrics.put(Metric::ServicesSystem, services(20));
    let mut rt = app(s, (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![system.into()], false));

    let mut rt = app(machine(Hub::Sound), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![], true));

    // A dialog keeps the keyboard.
    let mut rt = app(machine(Hub::Services), (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    let stop = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Stop")).expect("nothing to stop");
    let at = (stop.rect[0] + 5.0, stop.rect[1] + 5.0);
    rt.pointer_down(at.0, at.1);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(at.0, at.1);
    settle(&mut rt);
    assert!(rt.state.overlay.is_some());
    find(&mut rt);
    assert_eq!(focused(&rt), (vec![], false));
}

/// What services are doing ends at the same edge in every row, whatever can be done with them. Stopping one
/// moves nothing in its row but the buttons.
#[test]
fn the_states_of_services_stand_below_each_other() {
    let row = |name: &str, running: bool, can_enable: bool| {
        json!({"name": format!("{name}.service"), "about": "What it does", "state": if running { "running" } else { "dead" },
            "running": running, "failed": false, "at_start": true, "can_enable": can_enable})
    };
    let rows =
        [row("atmosd", true, false), row("both", true, true), row("plain", true, false), row("still", false, true)];
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Services);
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::ServicesUser, serde_json::from_value(table).unwrap());
        let mut rt = app(s, (width, 1200.0));
        if rt.elements().iter().any(|e| e.path.ends_with("list services.user more")) {
            press(&mut rt, "list services.user more");
        }
        let all = rt.elements();
        let ends: Vec<_> = ["atmosd", "both", "plain", "still"]
            .map(|name| {
                let row = format!("{name}.service/control/value-box");
                let e = all.iter().find(|e| e.path.ends_with(&row)).unwrap_or_else(|| panic!("no {name}"));
                e.rect[0] + e.rect[2]
            })
            .into();
        assert!(ends.iter().all(|end| (end - ends[0]).abs() < 1.0), "{ends:?} at {width}");
        // What they are stands over them, and ends where they do.
        let head =
            all.iter().find(|e| e.path.contains("list services.user heads") && e.text.as_deref() == Some("Status"));
        let [x, _, w, _] = head.unwrap().rect;
        assert!((x + w - ends[0]).abs() < 1.0, "the heading ends at {} at {width}", x + w);
    }
}

/// The order is that of the names on the page, not of what systemd calls them.
#[test]
fn services_are_in_the_order_of_their_names() {
    let row = |(name, running, failed): (&str, bool, bool)| json!({"name": name, "about": "", "state": "running", "running": running, "failed": failed, "at_start": false, "can_enable": false});
    let all = [
        ("app-print\\x2dapplet@autostart.service", true, false),
        ("at-spi-dbus-bus.service", true, false),
        ("dbus-:1.39-org.a11y.atspi.Registry@0.service", true, false),
        ("dbus-broker.service", true, false),
        ("NetworkManager.service", true, false),
        ("alsa.service", false, false),
        ("zram.service", false, true),
    ];
    let mut s = machine(Hub::Services);
    for (metric, list) in
        [(Metric::ServicesUser, "list services.user"), (Metric::ServicesSystem, "list services.system")]
    {
        s.metrics.put(metric, Reading { rows: all.map(row).to_vec(), ..reading(State::Ok, []) });
        let entries = atmos::pages::list_of(Hub::Services, list).unwrap().entries(&s);
        let names: Vec<_> = entries.iter().map(|e| e.title.as_str()).collect();
        let want = [
            "zram",
            "at-spi-dbus-bus",
            "dbus-broker",
            "NetworkManager",
            "org.a11y.atspi.Registry",
            "print-applet",
            "alsa",
        ];
        assert_eq!(names, want);
    }
    // By their names alone, once there are enough of them to be sorted.
    let more = ["b", "c", "d", "e"].map(|name| (name, name != "c", false));
    s.metrics.put(
        Metric::ServicesUser,
        Reading { rows: all.into_iter().chain(more).map(row).collect(), ..reading(State::Ok, []) },
    );
    let mut rt = app(s, (1040.0, 1600.0));
    press(&mut rt, "list services.user order-Service");
    let entries = atmos::pages::list_of(Hub::Services, "list services.user").unwrap().entries(&rt.state);
    let names: Vec<_> = entries.iter().map(|e| e.title.to_lowercase()).collect();
    assert!(names.is_sorted() && names.len() == 11, "{names:?}");
}

/// What starts at login comes first where the list is sorted by its switches, in the usual order among itself. What
/// has no switch comes last.
#[test]
fn a_list_is_sorted_by_its_switches() {
    let row = |i: usize| json!({"name": format!("prog{i:02}.service"), "about": "", "state": "running", "running": i != 3, "failed": false, "at_start": i % 4 == 3, "can_enable": i % 2 == 1});
    let rows = (0..12).map(row).collect();
    let mut s = machine(Hub::Services);
    s.metrics.put(Metric::ServicesUser, Reading { rows, ..reading(State::Ok, []) });
    let mut rt = app(s, (1040.0, 1600.0));
    let names = |rt: &Runtime<AppState>| {
        let entries = atmos::pages::list_of(Hub::Services, "list services.user").unwrap().entries(&rt.state);
        entries.iter().map(|e| e.title.trim_start_matches("prog").parse::<usize>().unwrap()).collect::<Vec<_>>()
    };
    let usual = names(&rt);
    press(&mut rt, "list services.user order-Starts at login");
    assert_eq!(names(&rt), [7, 11, 3, 1, 5, 9, 0, 2, 4, 6, 8, 10]);
    let said: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    for heading in ["Your services sorted by Starts at login", "Sort your services by Status"] {
        assert!(said.iter().any(|name| name == heading), "{heading}: {said:?}");
    }
    // The next window has it so, too.
    let next = AppState::remembering(rt.state.prefs.clone());
    assert_eq!(next.order_of(Metric::ServicesUser), 2);
    // Its name stands over the switches, as without a button around it.
    let [x, _, w, _] = rect_of(&rt, "order-Starts at login/Starts at login");
    let [sx, _, sw, _] = rect_of(&rt, "/list services.user prog07.service switch");
    assert!(((x + w) - (sx + sw)).abs() < 4.0, "{x} {w}, {sx} {sw}");
    press(&mut rt, "list services.user order-Status");
    assert_eq!(names(&rt), usual);
}

/// What programs and shells keep for themselves is not what anybody looks for.
#[test]
fn internal_variables_come_last() {
    let row = |name: &str, mine: bool| json!({"name": name, "value": "1", "mine": mine, "secret": false});
    let rows =
        vec![row("_", false), row("__MISE_EXE", false), row("EDITOR", false), row("PATH", false), row("_MINE", true)];
    let mut s = machine(Hub::Environment);
    s.metrics.put(Metric::EnvironmentVariables, Reading { rows, ..reading(State::Ok, []) });
    let entries = atmos::pages::list_of(Hub::Environment, "list environment.variables").unwrap().entries(&s);
    let names: Vec<_> = entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(names, ["_MINE", "EDITOR", "PATH", "_", "__MISE_EXE"]);
}

/// Where the variables come from is told above them, as only some can be changed here. A search needs no headings,
/// and neither does a list of variables that all come from the same place.
#[test]
fn variables_have_a_heading_for_where_they_come_from() {
    let row = |name: &str, mine: bool, file: Option<&str>| json!({"name": name, "value": "1", "mine": mine, "secret": false, "file": file});
    let mut rows = vec![
        row("PATH", false, None),
        row("EDITOR", false, Some("~/.config/uwsm/default")),
        row("MODE", true, None),
        row("LANG", false, None),
    ];
    // Fewer than these can't be searched.
    rows.extend((1..=8).map(|n| row(&format!("XKB_{n}"), false, None)));
    let shown = |rows: &[serde_json::Value], query: &str| {
        let mut s = machine(Hub::Environment);
        s.metrics.put(Metric::EnvironmentVariables, Reading { rows: rows.to_vec(), ..reading(State::Ok, []) });
        *s.field("list environment.variables") = rune::TextEdit::new(query);
        let rt = app(s, (560.0, 1200.0));
        let list = rt.elements().into_iter().filter(|e| e.path.contains("list environment.variables "));
        list.filter_map(|e| e.text).map(|text| crate::plain(&text)).collect::<Vec<_>>()
    };
    let headings = ["Added variables", "Variables from settings files", "Other variables"];
    let told = shown(&rows, "");
    let of: Vec<_> = told.iter().filter(|text| headings.contains(&text.as_str())).collect();
    assert_eq!(of, headings, "{told:?}");
    let found = shown(&rows, "mod");
    assert!(found.iter().any(|text| text == "MODE") && !found.iter().any(|text| text == "PATH"), "{found:?}");
    assert!(!found.iter().any(|text| headings.contains(&text.as_str())));
    let same = [rows[0].clone(), rows[3].clone()];
    assert!(!shown(&same, "").iter().any(|text| headings.contains(&text.as_str())));
}

/// A variable of any length can be copied whole. Neither its tooltip nor the question before it is replaced
/// covers the window with it.
#[test]
fn a_long_variable_is_copied_whole() {
    let long = "/usr/a-folder/bin:".repeat(300);
    let mut s = machine(Hub::Environment);
    let rows = json!([
        {"mine": true, "secret": false, "name": "EDITOR", "value": "nvim"},
        {"mine": false, "secret": false, "name": "EMPTY", "value": ""},
        {"mine": false, "secret": false, "name": "PATH", "value": long},
    ]);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (560.0, 900.0));
    let (copy, named) = ("list environment.variables PATH copy", |rt: &Runtime<AppState>, name: &str| {
        spoken(rt).iter().any(|(node, _)| node["role"] == "button" && node["name"] == name)
    });
    assert!(rt.find("list environment.variables EMPTY copy").is_none(), "there is nothing to copy");
    assert!(named(&rt, "Copy: PATH") && named(&rt, "Copy: EDITOR"));
    // They are below each other, whatever else is in the row.
    let right = |rt: &Runtime<AppState>, name: &str| {
        let [x, _, w, _] = rect_of(rt, &format!("/list environment.variables {name} copy"));
        x + w
    };
    assert_eq!(right(&rt, "PATH"), right(&rt, "EDITOR"));
    let before = rect_of(&rt, "/list environment.variables PATH hint");
    press(&mut rt, copy);
    assert_eq!(rt.copy_request.take().map(|copy| copy.content().text().to_string()), Some(long.clone()));
    assert!(named(&rt, "PATH copied"));
    assert_eq!(rect_of(&rt, "/list environment.variables PATH hint"), before, "it moved");

    let [x, y, w, h] = before;
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    let [_, _, _, high] = rect_of(&rt, "/tip");
    assert!(high > 100.0 && high < 220.0, "{high}");

    press(&mut rt, "environment.set button");
    write(&mut rt, "PATH");
    let said = texts(&rt).into_iter().find(|t| t.starts_with("This replaces")).unwrap();
    assert!(said.ends_with("…”.") && said.chars().count() < 150, "{said}");
}

/// A tooltip of two lines has them about equally long, and is no wider than they need.
#[test]
fn a_tooltip_is_as_wide_as_its_lines() {
    let about = "Reads the sensors of this machine for other programs";
    let mut s = machine(Hub::Services);
    let row = json!({"name": "reader.service", "about": about, "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true});
    s.metrics.put(Metric::ServicesUser, Reading { rows: vec![row], ..reading(State::Ok, []) });
    let mut rt = app(s, (560.0, 900.0));
    let line = rt.elements().into_iter().find(|e| e.path.ends_with("reader.service hint")).unwrap().rect;
    rt.pointer_move(line[0] + 20.0, line[1] + line[3] / 2.0);
    settle(&mut rt);
    let (tip, words) = (rect_of(&rt, "/tip"), rect_of(&rt, "/tip/what"));
    let whole = rune::text::advance(about, atmos::theme::type_::HINT);
    assert!(words[3] > 30.0 && words[3] < 34.0, "{words:?} isn't two lines");
    assert!(words[2] > whole / 2.0 && words[2] < whole * 0.65, "{words:?} for {whole}");
    assert!((tip[2] - words[2] - 16.0).abs() < 2.0, "{tip:?} around {words:?}");
}

/// Whoever has scrolled to another list searches that one, and isn't taken back to the first.
#[test]
fn ctrl_f_searches_the_list_that_is_in_sight() {
    let (user, system) = ("list services.user", "list services.system");
    let mut s = machine(Hub::Services);
    for (table, count) in [(Metric::ServicesUser, 20), (Metric::ServicesSystem, 200)] {
        let row = |i: usize| json!({"name": format!("unit-{i:03}.service"), "about": "", "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true});
        s.metrics.put(table, Reading { rows: (0..count).map(row).collect(), ..reading(State::Ok, []) });
        s.shown.insert(format!("list {}", table.name()), usize::MAX);
    }
    let mut rt = app(s, (1040.0, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let hint = |rt: &Runtime<AppState>| {
        let caps = rt.elements().into_iter().filter(|e| e.path.ends_with("/keys/F")).map(|e| e.path);
        caps.map(|path| if path.contains(user) { user } else { system }).collect::<Vec<_>>()
    };
    // How far to scroll, and what is searched there.
    let mut last = 0.0;
    for (to, list) in [(0.0, user), (400.0, user), (900.0, system), (4000.0, system), (400.0, user), (0.0, user)] {
        rt.wheel(700.0, 400.0, last - to);
        last = to;
        settle(&mut rt);
        settle(&mut rt);
        assert_eq!(rt.state.scrolled.get()[0], to);
        assert_eq!(hint(&rt), [list], "scrolled by {to}");
        assert_eq!(rt.state.looked_at.borrow().as_deref(), Some(list), "scrolled by {to}");
    }
    rt.wheel(700.0, 400.0, -1200.0);
    settle(&mut rt);
    rt.key(KeyEvent { key: Key::Command('f'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    let focused = rt.state.fields.iter().filter(|(_, edit)| edit.focused).map(|(key, _)| key.as_str());
    assert_eq!(focused.collect::<Vec<_>>(), [system]);
    assert!(rt.state.scrolled.get()[0] > 600.0, "it went back to the start");
}

/// What stands over the switches of a list is what they are called, and is there before the list is read,
/// in the same place. A switch beside "Running" would seem to stop a service.
#[test]
fn switches_have_their_name_above_them() {
    let cases = [
        (Hub::Workspaces, Metric::WorkspacesRules, "Keep open"),
        (Hub::Services, Metric::ServicesUser, "Starts at login"),
        (Hub::Services, Metric::ServicesSystem, "Starts at boot"),
    ];
    for (hub, table, name) in cases {
        for width in [480.0, 560.0, 1040.0] {
            // Beside a picker, a switch is its own.
            let s = if hub == Hub::Workspaces { super::with_another_display() } else { machine(hub) };
            let mut rt = app(s, (width, 6000.0));
            rt.poll = Some(atmos::live::poll);
            settle(&mut rt);
            let head = |rt: &Runtime<AppState>| {
                let found = rt.elements().into_iter().find(|e| e.text.as_deref() == Some(name));
                found.unwrap_or_else(|| panic!("no {name}")).rect
            };
            let read = head(&rt);
            let list = format!("list {}", table.name());
            let all = rt.elements();
            let switch = all.iter().find(|e| {
                let key = e.key.as_deref().unwrap_or_default();
                e.role == "switch" && key.starts_with(&list) && key.ends_with(" switch")
            });
            let switch = switch.unwrap_or_else(|| panic!("no switch in {list}"));
            assert!(switch.label.as_deref().unwrap_or_default().starts_with(name), "{:?}", switch.label);
            // They end at the same edge, but for the room to press around the switch.
            let ends = |[x, _, w, _]: [f32; 4]| x + w;
            assert!((ends(read) - ends(switch.rect)).abs() < 4.0 && read[1] < switch.rect[1], "{read:?}");
            // As it is while the list is being read again, in the room that it had.
            rt.state.metrics.put(table, reading(State::Pending, []));
            rt.invalidate();
            settle(&mut rt);
            assert_eq!(head(&rt), read, "{name}, {width}");
        }
    }
}

/// The numbers of a list have their name above them, which ends where they do, with or without buttons
/// after them.
#[test]
fn numbers_have_their_name_above_them() {
    let cases = [
        (Hub::Sentinel, Metric::SystemProcesses, ["Program", "Processor", "Memory"]),
        (Hub::Monitor, Metric::SystemProcesses, ["Program", "Processor", "Memory"]),
        (Hub::Software, Metric::SoftwarePackages, ["Package", "Version", "Size"]),
    ];
    for (hub, table, names) in cases {
        for width in [560.0, 1040.0] {
            let rt = app(machine(hub), (width, 6000.0));
            let all = rt.elements();
            let list = format!("list {}", table.name());
            let ends = |[x, _, w, _]: [f32; 4]| x + w;
            let heads = format!("/{list} heads/");
            let head = |name: &str| {
                let found = all.iter().find(|e| e.path.contains(&heads) && e.text.as_deref() == Some(name));
                found.unwrap_or_else(|| panic!("no {name} in {hub:?}")).rect
            };
            let under = |end: &str| -> Vec<_> {
                let rows = all.iter().filter(|e| e.path.contains(&format!("/{list} ")) && !e.path.contains(&heads));
                rows.filter(|e| e.path.ends_with(end)).map(|e| ends(e.rect)).collect()
            };
            let [_, value, amount] = names.map(head);
            let (values, amounts) = (under("/value-box"), under("/amount-box"));
            assert!(!values.is_empty() && !amounts.is_empty(), "{hub:?}: {values:?}, {amounts:?}");
            let [name, ..] = names.map(head);
            let middle = |[_, y, _, h]: [f32; 4]| y + h / 2.0;
            assert!([value, amount].iter().all(|one| (middle(*one) - middle(name)).abs() < 0.6), "{hub:?} {width}");
            assert!(values.iter().all(|end| (end - ends(value)).abs() < 1.5), "{hub:?} {width}: {value:?}, {values:?}");
            assert!(
                amounts.iter().all(|end| (end - ends(amount)).abs() < 1.5),
                "{hub:?} {width}: {amount:?}, {amounts:?}"
            );
        }
    }
}

/// A switch at the end of a row doesn't say what it is for. Something above it has to, in every list.
#[test]
fn no_list_has_switches_without_a_name() {
    let mut named = 0;
    for &hub in Hub::ALL {
        let s = machine(hub);
        let rt = app(machine(hub), (1040.0, 9000.0));
        for item in atmos::pages::of(hub) {
            for item in item.items {
                let atmos::pages::Item::List(list) = item else { continue };
                let entries = list.entries(&s);
                let Some((what, ..)) = entries.iter().find_map(|entry| entry.switch.as_ref()) else { continue };
                let all = texts(&rt);
                assert!(
                    all.iter().any(|text| !text.is_empty() && what.starts_with(text.as_str())),
                    "{hub:?} doesn't say “{what}”"
                );
                named += 1;
            }
        }
    }
    assert!(named >= 6, "{named}");
}

/// A program that runs twice, each time with several processes, is two rows. Which is which is told by
/// their first process, on the row, to who hears its buttons, and before it is ended.
#[test]
fn a_program_that_runs_twice_is_told_apart() {
    let process = |pid: &str, name: &str, parts: u32| json!({"pid": pid, "name": name, "user": "me", "own": true, "cpu": 1.0, "memory": 1.0, "parts": parts, "app": "", "icon": ""});
    let mut s = machine(Hub::Monitor);
    let rows = [process("70", "game", 8), process("80", "game", 8), process("90", "game", 2), process("95", "bar", 8)];
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::SystemProcesses, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 6000.0));
    let all = texts(&rt);
    for told in ["Process 70 and 7 others", "Process 80 and 7 others", "Process 90 and 1 other", "8 processes"] {
        assert_eq!(all.iter().filter(|text| *text == told).count(), 1, "{told}: {all:?}");
    }
    let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
    let name = "Force quit: game, Process 80 and 7 others";
    assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{names:?}");
    press(&mut rt, "list system.processes 80 button 1");
    settle(&mut rt);
    let question = "Process 80 and 7 others are stopped at once. Unsaved work is lost.";
    assert!(texts(&rt).iter().any(|text| text.replace('\u{a0}', " ") == question), "{:?}", texts(&rt));
}

/// What a value is stands over it where it doesn't say so by itself, and over nothing there is nothing.
#[test]
fn values_have_their_name_above_them() {
    let cases = [
        (Hub::Software, Metric::SoftwareUpdates, "Version"),
        (Hub::Drivers, Metric::HardwareGraphics, "Driver"),
        (Hub::Drivers, Metric::DriversFirmware, "Version"),
    ];
    for (hub, table, name) in cases {
        let heads = format!("/list {} heads/", table.name());
        for width in [560.0, 1040.0] {
            let rt = app(machine(hub), (width, 2000.0));
            let all = rt.elements();
            let end = |[x, _, w, _]: [f32; 4]| x + w;
            let head = all.iter().find(|e| e.path.contains(&heads) && e.text.as_deref() == Some(name));
            let head = end(head.unwrap_or_else(|| panic!("no {name} over {table:?}")).rect);
            let rows = all.iter().filter(|e| e.path.contains(&format!("/list {} ", table.name())));
            let values: Vec<_> = rows.filter(|e| e.path.ends_with("/value-box")).map(|e| end(e.rect)).collect();
            assert!(!values.is_empty() && values.iter().all(|value| (value - head).abs() < 1.5), "{table:?} {width}");
        }
        let mut s = machine(hub);
        s.metrics.put(table, reading(State::Ok, []));
        assert!(!app(s, (1040.0, 2000.0)).elements().iter().any(|e| e.path.contains(&heads)), "{table:?}");
    }
}

/// What a row says of a thing isn't closer to its buttons than these are to each other, or it would seem to
/// be one of them.
#[test]
fn a_value_keeps_away_from_the_buttons() {
    let mut seen = std::collections::BTreeSet::new();
    for width in [1040.0, 560.0] {
        for &hub in Hub::ALL {
            let rt = app(machine(hub), (width, 4000.0));
            let mut rows: std::collections::BTreeMap<String, Vec<(f32, f32, bool)>> = Default::default();
            for e in rt.elements().into_iter().filter(|e| e.text.is_some() && e.rect[2] > 0.0) {
                if let Some((row, inside)) = e.path.split_once("/control/") {
                    let button = inside.contains(" button ") && inside.ends_with("/label") || inside.contains(" show/");
                    rows.entry(row.into()).or_default().push((e.rect[0], e.rect[0] + e.rect[2], button));
                }
            }
            for (row, mut texts) in rows {
                texts.sort_by(|a, b| a.0.total_cmp(&b.0));
                for two in texts.windows(2).filter(|two| two[1].2 && !two[0].2) {
                    // Buttons are 24 apart. All is drawn smaller in the narrow window.
                    assert!(two[1].0 - two[0].1 >= 24.0 * 0.9, "{hub:?} {width} {row}: {two:?}");
                    seen.insert(hub.slug());
                }
            }
        }
    }
    for hub in ["sentinel", "software", "services", "disks"] {
        assert!(seen.contains(hub), "{hub} has none: {seen:?}");
    }
}

/// A row that leaves makes room at once, and one that comes has its room. On its way, the row below would lie
/// over it, one name and one switch over the other.
#[test]
fn a_row_that_leaves_is_gone_at_once() {
    let mut rt = app(machine(Hub::Applications), (1040.0, 1600.0));
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let mut read = |names: &[&str]| {
        let row = |name: &&str| json!({"id": name, "name": name, "command": "", "on": true, "icon": ""});
        let rows: Vec<_> = names.iter().map(row).collect();
        rt.update(|s, _| s.metrics.put(Metric::AppsStartup, Reading { rows, ..reading(State::Ok, []) }));
        let drawn = |rt: &Runtime<AppState>| {
            // Without the dot at the top, which beats all the time.
            let all = rt.instances.iter().filter(|i| i.rect[1] > 60.0);
            all.map(|i| (i.rect.map(f32::round), i.fill.map(|v| (v * 50.0).round()))).collect::<Vec<_>>()
        };
        // Whether anything moved is known with the first frame, and what is in sight with the second.
        (0..2).for_each(|_| _ = rt.frame(1.0 / 60.0));
        let at_once = drawn(&rt);
        settle(&mut rt);
        assert_eq!(at_once.len(), drawn(&rt).len(), "{names:?}");
        assert_eq!(at_once, drawn(&rt), "{names:?}");
        rect_of(&rt, "list apps.startup Tray")[1]
    };
    read(&["Keyring", "Notes", "Tray"]);
    // The next reading isn't what a placeholder stood for.
    let below = read(&["Keyring", "Notes", "Tray"]);
    let above = read(&["Keyring", "Tray"]);
    assert!(above < below - 30.0, "{above} {below}");
    assert_eq!(read(&["Keyring", "Notes", "Tray"]), below);
    assert!(read(&["Tray", "Keyring", "Notes"]) < above);
}

/// In high contrast such a button has an edge like every other control, and it is that which ends where the
/// others do. What stands before the buttons stays in its column.
#[test]
fn quiet_buttons_have_an_edge_in_high_contrast() {
    for (high, width) in [(false, 1040.0), (true, 1040.0), (false, 560.0), (true, 560.0)] {
        let shown = |hub| {
            let mut s = machine(hub);
            s.metrics
                .put(Metric::AccessibilityHighContrast, super::single(State::Ok, atmos::metrics::Value::Flag(high)));
            app(s, (width, 2000.0))
        };
        let mut rt = shown(Hub::Bluetooth);
        settle(&mut rt);
        let edged = |rt: &Runtime<AppState>, [x, y, w, h]: [f32; 4]| {
            let at =
                |r: [f32; 4]| [(r[0], x), (r[1], y), (r[2], w), (r[3], h)].iter().all(|(a, b)| (a - b).abs() < 1.0);
            rt.instances.iter().any(|i| at(i.rect) && i.border[3] > 0.2 && i.params[0] > 0.0)
        };
        let nearby =
            rt.elements().into_iter().find(|e| e.path.ends_with(" button 0") && e.path.contains("bluetooth.nearby"));
        let pair = nearby.unwrap().rect;
        assert_eq!(edged(&rt, pair), high, "{width}: {pair:?}");
        let scan = rect_of(&rt, "bluetooth.scan button");
        // All is drawn smaller in the narrow window.
        let unit = scan[3] / 28.0;
        let over = (pair[0] + pair[2] - scan[0] - scan[2]) / unit;
        assert!((over - if high { 0.0 } else { 8.0 }).abs() < 0.6, "high {high} at {width}: {over}");

        let mut rt = shown(Hub::Sentinel);
        settle(&mut rt);
        let of =
            |e: &rune::runtime::ElementInfo| e.path.contains("list system.processes") && e.path.ends_with("amount-box");
        let ends: Vec<_> = rt.elements().iter().filter(|e| of(e)).map(|e| e.rect[0] + e.rect[2]).collect();
        assert!(ends.len() >= 3 && ends.iter().all(|end| (end - ends[0]).abs() < 0.6), "high {high}: {ends:?}");
    }
}

/// What someone set comes before the hundreds of variables that programs set: first in Atmos, where it can be
/// changed, then in a file of their own, which is named and opens.
#[test]
fn a_variable_says_which_file_sets_it() {
    let row = |name: &str, mine: bool, file: Option<&str>| json!({"name": name, "value": "x", "mine": mine, "secret": false, "file": file});
    let file = "~/.config/uwsm/env.d/50-drm-devices.conf";
    let rows = [row("A", false, None), row("EDITOR", false, Some(file)), row("MINE", true, None)];
    for size in [(1040.0, 900.0), (560.0, 900.0)] {
        let mut s = machine(Hub::Environment);
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
        let mut rt = app(s, size);
        let [a, editor, mine] =
            ["A", "EDITOR", "MINE"].map(|name| rect_of(&rt, &format!("/list environment.variables {name}")));
        assert!(mine[1] < editor[1] && editor[1] < a[1], "{size:?}: {mine:?} {editor:?} {a:?}");
        assert_eq!((editor[3], mine[3]), (a[3], a[3]), "{size:?}");
        // Of a long path the end, which names the file.
        let shown = texts(&rt).into_iter().find(|t| t.ends_with("/50-drm-devices.conf")).unwrap();
        assert!(shown.starts_with("…/") && file.ends_with(shown.trim_start_matches('…')), "{size:?}: {shown}");
        press(&mut rt, "list environment.variables EDITOR button 0");
        let call = asked(&mut rt).to_string();
        assert!(call.contains("environment.edit") && call.contains("EDITOR"), "{call}");
    }
}

/// The value of a variable is read letter by letter, whatever is in it. In the letters of the page, so many
/// narrow ones would fit, and all of them told by a tooltip when they don't.
#[test]
fn variables_are_in_code_letters() {
    let tells = |letters: usize| {
        let value = "i".repeat(letters);
        let row = json!({"name": "NARROW", "value": value, "mine": true, "secret": false});
        let mut s = machine(Hub::Environment);
        let table = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [row]})).unwrap();
        s.metrics.put(Metric::EnvironmentVariables, table);
        let mut rt = app(s, (560.0, 900.0));
        let [x, y, _, h] = rect_of(&rt, "/list environment.variables NARROW hint");
        rt.pointer_move(x + 20.0, y + h / 2.0);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let tip = rt.elements().into_iter().find(|e| e.path.ends_with("/tip/what") && e.text.as_ref() == Some(&value));
        tip.map(|tip| tip.rect[3])
    };
    assert_eq!(tells(12), None);
    // The tooltip is in the same letters, of which it takes two lines.
    let high = tells(60).unwrap();
    assert!(high > 30.0, "{high}");
}

/// Whether there is anything to update stands beside the button that does it, on the page without the list.
#[test]
fn the_update_button_says_how_much_there_is() {
    let rows = |names: &[&str]| {
        let row = |name: &&str| json!({"name": name, "version": "1.0-1", "available": "1.1-1"});
        let rows: Vec<_> = names.iter().map(row).collect();
        serde_json::from_value::<Reading>(json!({"state": "ok", "at": 1, "rows": rows})).unwrap()
    };
    assert!(atmos::pages::metrics(Hub::System).contains(&Metric::SoftwareUpdates));
    let mut rt = app(machine(Hub::System), (1040.0, 1400.0));
    for (names, says) in [(&[][..], "Up to date"), (&["one"], "1 update"), (&["one", "two"], "2 updates")] {
        rt.state.metrics.put(Metric::SoftwareUpdates, rows(names));
        rt.invalidate();
        settle(&mut rt);
        assert!(texts(&rt).iter().any(|text| text == says), "{says}: {:?}", texts(&rt));
    }
    // The number leads to what it counts, and going back is to it.
    let count = "system.update count";
    assert_eq!(spoken(&rt).iter().filter(|(node, _)| node["name"] == "Show 2 updates").count(), 1);
    press(&mut rt, count);
    assert_eq!(rt.state.active_hub, Hub::Software);
    assert_eq!(rt.state.sought.as_deref(), Some("list software.updates"));
    assert!(texts(&rt).contains(&"one".into()));
    rt.state.go_back(false);
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::System);
    rt.state.metrics.put(Metric::SoftwareUpdates, rows(&[]));
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find(count).is_none(), "there is nothing to show");

    // What isn't known is not "Up to date".
    rt.state.metrics.put(Metric::SoftwareUpdates, reading(State::Failed, []));
    rt.invalidate();
    settle(&mut rt);
    let all = texts(&rt);
    assert!(
        !all.iter().any(|text| text.ends_with("updates") && text.starts_with('2') || text == "Up to date"),
        "{all:?}"
    );
}

/// The search looks through the shortcuts of Atmos, too, and the button under the list only brings the desktop's.
/// So their numbers differ, and each says what it counts.
#[test]
fn the_numbers_of_shortcuts_say_what_they_count() {
    let row = |i: usize| json!({"id": format!("row-{i}"), "keys": format!("Super + F{i}"), "does": format!("Thing {i}"), "also": ""});
    let rows: Vec<_> = (0..60).map(row).collect();
    let mut s = machine(Hub::Keybindings);
    s.metrics
        .put(Metric::KeysShortcuts, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
    let rt = app(s, (1040.0, 1400.0));
    let all = texts(&rt);
    assert!(all.contains(&"Show all 60 desktop shortcuts".into()), "{all:?}");
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Search all shortcuts"));
}

/// A window can be seen by others and photographed. What may be a password is neither in the list, nor in what
/// is asked before it is replaced, nor in what is said once it is taken back.
#[test]
fn a_secret_variable_is_not_shown() {
    let rows = json!([
        {"mine": true, "secret": true, "name": "API_KEY", "value": "hunter2"},
        {"mine": true, "secret": false, "name": "EDITOR", "value": "nvim"},
        {"mine": false, "secret": true, "name": "GITHUB_TOKEN", "value": ""},
    ]);
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    let mut s = machine(Hub::Environment);
    s.metrics.put(Metric::EnvironmentVariables, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 900.0));
    let hides = |rt: &Runtime<AppState>| {
        let said = rt.accessibility_json().to_string() + &texts(rt).join("\n");
        assert!(!said.contains("hunter2"), "{said}");
    };
    let sent = |rt: &mut Runtime<AppState>, value: &str| {
        let value = json!({"name": "API_KEY", "value": value});
        assert_eq!(super::asked(rt), json!({"op": "actions.run", "key": "environment.set", "value": value}));
    };
    let hidden = "Hidden, may be a password or key";
    assert_eq!(texts(&rt).iter().filter(|text| *text == hidden).count(), 2);
    hides(&rt);
    // It can be copied where Atmos knows it.
    assert!(rt.find("list environment.variables API_KEY copy").is_some());
    assert!(rt.find("list environment.variables GITHUB_TOKEN copy").is_none());

    // Adding one that is there tells that it is replaced, but not what.
    press(&mut rt, "environment.set button");
    write(&mut rt, "API_KEY");
    hides(&rt);
    assert!(texts(&rt).iter().any(|text| text.starts_with("This replaces the current value")));
    // What is typed for it is dots, also what was there before the name said so.
    let secure = |rt: &Runtime<AppState>| rt.state.fields["dialog-value"].is_secure();
    assert!(secure(&rt) && rt.find("dialog-value-reveal").is_some());
    key(&mut rt, Key::Backspace);
    settle(&mut rt);
    assert!(!secure(&rt) && rt.find("dialog-value-reveal").is_none());
    key(&mut rt, Key::Tab);
    write(&mut rt, "hunter2");
    assert!(texts(&rt).iter().any(|text| text == "hunter2"));
    press(&mut rt, "dialog-name");
    key(&mut rt, Key::End);
    write(&mut rt, "Y");
    settle(&mut rt);
    assert_eq!((rt.state.typed("dialog-name"), rt.state.typed("dialog-value")), ("API_KEY", "hunter2"));
    hides(&rt);
    key(&mut rt, Key::Escape);

    // Changing it begins with what it is, as dots. The space that a key was copied with is no part of it.
    press(&mut rt, "list environment.variables API_KEY button 0");
    hides(&rt);
    write(&mut rt, "swordfish ");
    press(&mut rt, "dialog-accept");
    sent(&mut rt, "swordfish");
    rt.state.metrics.answer(1_000_001, Ok(String::new()));
    rt.state.settle_dialog();
    rt.invalidate();
    settle(&mut rt);
    press(&mut rt, "take-back");
    sent(&mut rt, "hunter2");
    rt.state.metrics.answer(1_000_002, Ok(String::new()));
    rt.state.tell(1.0);
    rt.invalidate();
    settle(&mut rt);
    hides(&rt);
    assert!(texts(&rt).iter().any(|text| text == "API_KEY is set again"), "{:?}", texts(&rt));
}

/// Which apps are on a workspace is told beside how many windows it has. Where that isn't known, only the number.
#[test]
fn a_workspace_tells_its_apps() {
    let mut rt = app(machine(Hub::Workspaces), (1040.0, 1200.0));
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|text| text == what);
    // Games by their titles.
    assert!(says(&rt, "3 windows · Battle.net, Firefox, Star Racer"), "{:?}", texts(&rt));
    assert!(says(&rt, "3 windows · Firefox, mail.example.com, org.example.Terminal"));
    assert!(says(&rt, "No windows"));
    let on = |name: &str, windows: u32, apps: &str| json!({"name": name, "display": "eDP-1", "windows": windows, "apps": apps});
    let rows = vec![on("1", 2, ""), on("2", 1, "Firefox")];
    rt.state.metrics.put(Metric::WorkspacesOpen, Reading { rows, ..reading(State::Ok, []) });
    rt.invalidate();
    settle(&mut rt);
    assert!(says(&rt, "2 windows") && says(&rt, "1 window · Firefox"));
}

/// Whoever hears a row doesn't hear what stands over its columns. "0.0%, 409 MB" could be anything.
#[test]
fn a_value_is_heard_with_the_name_of_its_column() {
    let hears = |hub: Hub, said: &str| {
        let rt = app(machine(hub), (1040.0, 4000.0));
        let names: Vec<_> = spoken(&rt).iter().filter_map(|(n, _)| Some(n["name"].as_str()?.to_string())).collect();
        assert!(names.iter().any(|name| name == said), "{hub:?} doesn't say {said}: {names:?}");
        // It looks as it did.
        let (column, value) = said.split_once(": ").unwrap();
        let seen = texts(&rt);
        assert!(!seen.iter().any(|t| t == said) && seen.iter().any(|t| t == value), "{hub:?} shows {column}");
    };
    hears(Hub::Monitor, "Processor: 0.0%");
    hears(Hub::Monitor, "Memory: 409 MB");
    hears(Hub::Monitor, "Temperature: 47 °C");
    hears(Hub::Monitor, "Limit: 100 °C");
    hears(Hub::Software, "Version: 5.1");
    hears(Hub::Services, "Status: Running");
    // Without a name over it, a value is all there is to say.
    let rt = app(machine(Hub::Input), (1040.0, 4000.0));
    assert!(spoken(&rt).iter().any(|(node, _)| node["name"] == "Touchpad"));
}

/// "Scan for networks" isn't heard as "Scan: Scan for networks". The button of an app says what it does to it all the
/// same, whatever that is called.
#[test]
fn nothing_is_heard_twice() {
    let names = |rt: &Runtime<AppState>| -> Vec<String> {
        spoken(rt).iter().filter_map(|(node, _)| Some(node["name"].as_str()?.to_string())).collect()
    };
    for &hub in Hub::ALL {
        for name in names(&app(machine(hub), (1040.0, 6000.0))) {
            let twice = name.split_once(": ").is_some_and(|(does, what)| what.starts_with(&format!("{does} ")));
            assert!(!twice, "{hub:?}: {name}");
        }
    }
    let mut s = machine(Hub::Applications);
    let office =
        json!({"id": "office", "name": "Open Office", "comment": "", "source": "You", "icon": "", "at_login": false});
    s.metrics
        .put(Metric::AppsInstalled, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": [office]})).unwrap());
    assert!(names(&app(s, (1040.0, 3000.0))).contains(&"Open: Open Office".into()));
    let names = names(&app(machine(Hub::Diagnostics), (1040.0, 6000.0)));
    assert!(names.iter().any(|name| name == "2 crashes") && !names.iter().any(|name| name.starts_with("Crashes: ")));
}

/// Far down a list nothing else says what a switch is for. The headings go when the last row does.
#[test]
fn the_headings_of_a_list_stay_in_view() {
    let app_row = |i: usize| json!({"id": format!("app{i:02}"), "name": format!("App {i:02}"), "comment": "", "source": "You", "icon": "", "at_login": i == 19});
    let mut s = machine(Hub::Applications);
    let rows: Vec<_> = (0..20).map(app_row).collect();
    let table = json!({"state": "ok", "at": 1, "rows": rows});
    s.metrics.put(Metric::AppsInstalled, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 700.0));
    let heads = "list apps.installed heads";
    let row = |rt: &Runtime<AppState>, i: usize| rect_of(rt, &format!("app{i:02} label"));
    let page = rect_of(&rt, &format!("{}-scroll-area", atmos::state::page_key(Hub::Applications)));
    let natural = rect_of(&rt, heads)[1] - row(&rt, 0)[1];

    let scrolled = |rt: &mut Runtime<AppState>, by: f32| {
        rt.wheel(700.0, 400.0, by);
        settle(rt);
    };
    let down = row(&rt, 8)[1] - 300.0;
    scrolled(&mut rt, -down);
    let [_, top, _, high] = rect_of(&rt, heads);
    assert!((top - page[1]).abs() < 1.0, "it is at {top}, and the page at {}", page[1]);
    assert!(row(&rt, 0)[1] < top);
    // What is below it isn't reached through it.
    let (x, y) = rt.find("list apps.installed order-Starts at login").unwrap();
    assert!(y > top && y < top + high);

    // Sorted by the other column, the first of the new order is right below it, and it is where it was.
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    let after = rect_of(&rt, heads);
    assert!((after[1] - top).abs() < 1.0, "from {top} to {}", after[1]);
    let first = row(&rt, 19)[1];
    assert!((after[1] - first - natural).abs() < 1.5, "the first is at {first}, and the headings at {}", after[1]);

    scrolled(&mut rt, -5000.0);
    let last = rect_of(&rt, "app18 label");
    assert!(rect_of(&rt, heads)[1] <= last[1], "it goes with the last row");
}

/// A program whose crashes one hears of is silenced where they are counted, unless one hears of none.
#[test]
fn a_program_that_crashes_is_silenced() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    let last = (now - 3.5 * 3600.0) * 1000.0;
    let rows = json!([
        {"name": "paint", "path": "~/bin/paint", "times": 1250.0, "notify": true, "last": last},
        {"name": "tool", "path": "/usr/bin/tool", "times": 1.0, "notify": true},
        {"name": "noisy", "path": "", "times": 0.0, "notify": false},
    ]);
    let table = || serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    for (all, sent) in [(true, 1), (false, 0)] {
        for width in [560.0, 1040.0] {
            let mut s = machine(Hub::Diagnostics);
            s.metrics.put(Metric::DiagnosticsCrashes, table());
            s.metrics.put(Metric::TweaksCrashReports, crate::single(State::Ok, atmos::metrics::Value::Flag(all)));
            let mut rt = app(s, (width, 3000.0));
            for says in ["1250 crashes", "1 crash", "No crashes", "Last crash 3 h ago · ~/bin/paint", "/usr/bin/tool"]
            {
                assert!(texts(&rt).iter().any(|t| t == says), "{says}: {:?}", texts(&rt));
            }
            if let Some((x, y)) = rt.find("list diagnostics.crashes paint switch") {
                rt.pointer_move(x, y);
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                settle(&mut rt);
            }
            assert_eq!(rt.state.metrics.unsent.len(), sent, "all of them: {all}");
            // One without a crash has none to look into.
            assert!(rt.find("list diagnostics.crashes noisy button 0").is_none());
            if all {
                let value = json!({"name": "paint", "on": false});
                assert_eq!(
                    asked(&mut rt),
                    json!({"op": "actions.run", "key": "diagnostics.notify_crashes", "value": value})
                );
                press(&mut rt, "list diagnostics.crashes tool button 0");
                let value = json!({"name": "tool"});
                assert_eq!(
                    asked(&mut rt),
                    json!({"op": "actions.run", "key": "diagnostics.diagnose_crash", "value": value})
                );
            }
        }
    }
}

/// The programs that crash most stand first. A long list can also go by their names, or by which are silent.
#[test]
fn crashed_programs_are_sorted_by_their_columns() {
    let rows: Vec<_> = (0..12)
        .map(|n| json!({"name": format!("p{:02}", 11 - n), "path": "", "times": (n * 5 % 12) as f64, "notify": n != 3}))
        .collect();
    let mut s = machine(Hub::Diagnostics);
    s.metrics.put(
        Metric::DiagnosticsCrashes,
        serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap(),
    );
    let mut rt = app(s, (1040.0, 3000.0));
    let first = |rt: &Runtime<AppState>| {
        let top = |n: &usize| rect_of(rt, &format!("/list diagnostics.crashes p{n:02}"))[1];
        (0..12).min_by(|a, b| top(a).total_cmp(&top(b))).unwrap()
    };
    // 7 × 5 is 11 more than two dozen.
    assert_eq!(first(&rt), 11 - 7);
    for (head, is) in [("Program", 0), ("Notify", 11 - 7), ("Crashes", 11 - 7)] {
        press(&mut rt, &format!("list diagnostics.crashes order-{head}"));
        assert_eq!(first(&rt), is, "{head}");
    }
    // The name of a column ends where its values do.
    let right = |rt: &Runtime<AppState>, what: &str| {
        let words = rt.elements().into_iter().filter(|e| e.text.as_deref().is_some_and(|t| crate::plain(t) == what));
        words.map(|e| e.rect[0] + e.rect[2]).fold(0.0, f32::max)
    };
    let (head, value) = (right(&rt, "Crashes"), right(&rt, "11 crashes"));
    assert!((head - value).abs() < 16.0, "{head}, {value}");
}

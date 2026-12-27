//! The search of a list.

use crate::{announced, app, key, machine, plain, press, reading, rect_of, settle, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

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

    let row = |i| json!({"id": format!("row-{i}"), "does": format!("Something {i}"), "keys": format!("Super + F{i}"), "also": []});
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
    let typed = |rt: &Runtime<AppState>| (rt.state.typed(list).to_string(), rt.state.form.fields[list].focused);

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
    assert!((end("list environment.variables-clear/label") - (end("no match") - atmos::ui::kit::ROW_PAD)).abs() < 1.0);
    press(&mut rt, "list environment.variables-clear");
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
    assert!(rt.state.search.field.focused && rt.state.search.query.is_empty() && rt.find("nav-home").is_some());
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
        let row = |i: usize| json!({"name": format!("unit-{i:02}.service"), "title": format!("unit-{i:02}"), "about": "", "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true});
        Reading { rows: (0..count).map(row).collect(), ..reading(State::Ok, []) }
    };
    let (user, system) = ("list services.user", "list services.system");
    let focused = |rt: &Runtime<AppState>| {
        let fields = rt.state.form.fields.iter().filter(|(_, edit)| edit.focused).map(|(key, _)| key.clone());
        (fields.collect::<Vec<_>>(), rt.state.search.field.focused)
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
    assert_eq!(rt.state.scroll.at.get()[0], 0.0, "what is in sight stays where it is");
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
    assert_eq!(rt.state.scroll.at.get()[0], 0.0);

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

/// Whoever has scrolled to another list searches that one, and isn't taken back to the first.
#[test]
fn ctrl_f_searches_the_list_that_is_in_sight() {
    let (user, system) = ("list services.user", "list services.system");
    let mut s = machine(Hub::Services);
    for (table, count) in [(Metric::ServicesUser, 20), (Metric::ServicesSystem, 200)] {
        let row = |i: usize| json!({"name": format!("unit-{i:03}.service"), "title": format!("unit-{i:03}"), "about": "", "state": "active", "running": true, "failed": false, "at_start": true, "can_enable": true});
        s.metrics.put(table, Reading { rows: (0..count).map(row).collect(), ..reading(State::Ok, []) });
        s.long.shown.insert(format!("list {}", table.name()), usize::MAX);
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
        assert_eq!(rt.state.scroll.at.get()[0], to);
        assert_eq!(hint(&rt), [list], "scrolled by {to}");
        assert_eq!(rt.state.long.looked_at.borrow().as_deref(), Some(list), "scrolled by {to}");
    }
    rt.wheel(700.0, 400.0, -1200.0);
    settle(&mut rt);
    rt.key(KeyEvent { key: Key::Command('f'), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } });
    settle(&mut rt);
    let focused = rt.state.form.fields.iter().filter(|(_, edit)| edit.focused).map(|(key, _)| key.as_str());
    assert_eq!(focused.collect::<Vec<_>>(), [system]);
    assert!(rt.state.scroll.at.get()[0] > 600.0, "it went back to the start");
}

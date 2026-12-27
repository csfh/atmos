//! Searching from the keyboard, and in a narrow window.

use crate::{app, key, machine, press, rect_of, settle, write};
use atmos::metrics::{Action, Call, Metric};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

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
    assert!(rt.state.search.field.focused);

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
    assert_eq!((rt.state.active_hub, rt.state.searching(), rt.state.search.field.focused), (chosen, false, false));

    let mut rt = search("caps lock");
    let at = rt.state.found().iter().position(|f| f.key.as_deref() == Some("input.caps_lock")).unwrap();
    (0..at).for_each(|_| key(&mut rt, Key::Down));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, rt.state.arrival.sought.as_deref()), (Hub::Input, Some("input.caps_lock")));

    // Nothing found, nothing to open.
    let mut rt = search("zzz");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Home);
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
        assert!(bar(&rt)[2] > 150.0 && rt.state.search.field.focused);
        assert_eq!(places(&rt), before, "the page moved");
        rt
    };

    let mut rt = open();
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(bar(&rt)[2] < 100.0 && rt.state.search.query.is_empty());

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
    assert!(rt.state.search.field.focused);
    write(&mut rt, " ");
    assert_eq!((rt.state.search.field.text.as_str(), rt.state.search.query.as_str()), ("", ""));
    assert!(rt.state.search.field.focused && !has(&rt, "clear"));
    assert_eq!(nav(&rt), was, "the sidebar moved");
    write(&mut rt, "s");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    let on = rt.state.search.row.clone();
    assert!(on.is_some());
    write(&mut rt, " ");
    assert_eq!((rt.state.search.query.as_str(), &rt.state.search.row), ("s ", &on));
    write(&mut rt, "e");
    assert_eq!(rt.state.search.row, None);

    // In a list and in a menu.
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    press(&mut rt, "system.timezone-trigger");
    settle(&mut rt);
    write(&mut rt, " ");
    assert!(rt.state.typed("menu-find").is_empty() && !has(&rt, "clear"));
    let mut s = machine(Hub::Services);
    let row = |i: usize| json!({"name": format!("unit{i:02}.service"), "title": format!("unit{i:02}"), "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true});
    let table = json!({"state": "ok", "at": 1, "rows": (0..40).map(row).collect::<Vec<_>>()});
    s.metrics.put(Metric::ServicesUser, serde_json::from_value(table).unwrap());
    let mut rt = app(s, (1040.0, 1200.0));
    press(&mut rt, "list services.user");
    write(&mut rt, " ");
    assert!(rt.state.typed("list services.user").is_empty() && !has(&rt, "clear"));
    write(&mut rt, "7");
    assert!(rt.state.typed("list services.user") == "7" && has(&rt, "clear"));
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

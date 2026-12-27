//! The window itself: the sidebar, the bar at the top, favorites, and the way back.

use super::{app, asked, key, machine, press, put_changes, reading, rect_of, settle, single, texts, write};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::state::{Goal, Span};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, PointerButton, Runtime};
use serde_json::json;

#[test]
fn slugs_lead_to_pages() {
    assert_eq!(Hub::from_slug("home"), Some(Hub::Home));
    assert_eq!(Hub::from_slug("network/wifi"), Some(Hub::Network));
    assert_eq!(Hub::from_slug("unknown-hub"), None);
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

/// Whoever follows a link comes back to where they were on the page.
#[test]
fn going_back_leads_to_where_one_was() {
    let alt = |rt: &mut Runtime<AppState>, key: Key| {
        rt.key(KeyEvent { key, mods: Mods { alt: true, ..Mods::default() } });
        settle(rt);
    };
    let at = |rt: &Runtime<AppState>| rt.state.scroll.at.get()[0];
    let mut s = machine(Hub::Software);
    let rows: Vec<_> = (0..300)
        .map(|i| json!({"name": format!("package-{i}"), "version": "1", "about": "x", "size": 1, "source": "Arch"}))
        .collect();
    let packages: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
    s.metrics.put(Metric::SoftwarePackages, packages.clone());
    s.long.shown.insert("list software.packages".into(), usize::MAX);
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
        if rt.state.metrics.awaits(metric) {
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
        // Past every package.
        for _ in 0..900 {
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

/// With all that the bar at the top can have in it, there is room for it in the smallest window.
#[test]
fn the_bar_at_the_top_has_room() {
    for &hub in Hub::ALL {
        let mut s = machine(hub);
        put_changes(
            &mut s,
            [
                json!({"id": "1", "name": "security.firewall", "was": "true", "now": "false", "undo": true, "next": "undo"}),
            ],
        );
        s.metrics.lose(Some("the Atmos service stopped"));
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
        put_changes(
            &mut s,
            [
                json!({"id": "1", "name": "security.firewall", "was": "true", "now": "false", "undo": true, "next": "undo"}),
            ],
        );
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

/// What is being used is still there when the desktop gives the window another size: the button under its menu, and the
/// result that Return opens. A menu of the right button would no longer be at what it is for.
#[test]
fn what_is_used_stays_in_view_when_the_window_gets_smaller() {
    let open = |hub: Hub| {
        let mut rt = app(machine(hub), (1040.0, 900.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        rt.invalidate();
        settle(&mut rt);
        rt
    };
    let to = |rt: &mut Runtime<AppState>, size: (f32, f32)| {
        rt.set_viewport(size, 1.0);
        (0..3).for_each(|_| settle(rt));
    };
    let small = [(1040.0, 500.0), (560.0, 420.0)];

    let mut rt = open(Hub::System);
    press(&mut rt, "system.timezone-trigger");
    settle(&mut rt);
    for size in small {
        to(&mut rt, size);
        assert!(rt.state.overlay.is_some());
        let [_, y, _, h] = rect_of(&rt, "/system.timezone-trigger");
        assert!(y >= 46.0 && y + h <= size.1, "the button is at {y} of {size:?}");
    }

    let mut rt = open(Hub::Home);
    key(&mut rt, Key::Text("/".into()));
    settle(&mut rt);
    write(&mut rt, "s");
    settle(&mut rt);
    for _ in 0..11 {
        key(&mut rt, Key::Down);
        settle(&mut rt);
    }
    let found = rt.state.found();
    let row = format!("/{}", found[rt.state.highlighted(&found)].row());
    assert!(rect_of(&rt, &row)[1] > 420.0, "it would be out of sight");
    for size in small {
        to(&mut rt, size);
        let [_, y, _, h] = rect_of(&rt, &row);
        assert!(y >= 46.0 && y + h <= size.1, "the result is at {y} of {size:?}");
    }

    let mut rt = open(Hub::System);
    let [x, y, w, h] = rect_of(&rt, "/nav-tweaks");
    rt.secondary_down(x + w / 2.0, y + h / 2.0);
    rt.secondary_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(rt.state.menu.context.is_some());
    to(&mut rt, small[0]);
    assert!(rt.state.menu.context.is_none());
}

/// How charts, lists and the sidebar are shown is set in atmosd, so the next window shows them so, too.
#[test]
fn a_window_opens_as_the_last_was_left() {
    let mut rt = app(machine(Hub::Monitor), (1040.0, 900.0));
    press(&mut rt, "span-month");
    rt.state.turn(Metric::ServicesUser, 2);
    rt.state.turn(Metric::SoftwarePackages, 1);
    press(&mut rt, "fold-sidebar");
    let sent: Vec<_> =
        rt.state.metrics.unsent.iter().map(|body| (body["key"].clone(), body["value"].clone())).collect();
    let want = [
        ("atmos.chart_span", json!("month")),
        ("atmos.list_orders", json!("services.user 2")),
        ("atmos.list_orders", json!("services.user 2, software.packages 1")),
        ("atmos.compact_sidebar", json!(true)),
    ];
    assert_eq!(sent, want.map(|(name, value)| (json!(name), value)));

    let mut next = app(machine(Hub::Monitor), (1040.0, 900.0));
    next.poll = Some(atmos::live::poll);
    settle(&mut next);
    assert_eq!(next.state.views, Default::default());
    let set = |rt: &mut Runtime<AppState>, metric, value| {
        rt.state.metrics.put(metric, single(State::Ok, value));
        settle(rt);
    };
    set(&mut next, Metric::AtmosChartSpan, Value::Text("month".into()));
    // What a later Atmos has besides is left out.
    let orders = "services.user 2, gone.list 1, software.packages 1, system.processes x";
    set(&mut next, Metric::AtmosListOrders, Value::Text(orders.into()));
    set(&mut next, Metric::AtmosCompactSidebar, Value::Flag(true));
    assert_eq!(next.state.views, rt.state.views);
    // Its own choice counts until something else is set elsewhere.
    next.state.look_back(Span::Hour);
    set(&mut next, Metric::AtmosCompactSidebar, Value::Flag(false));
    assert_eq!((next.state.views.span, next.state.views.folded), (Span::Hour, false));

    // A list too short to have the control is in its usual order.
    let mut s = machine(Hub::Software);
    let usual = texts(&app(machine(Hub::Software), (1040.0, 900.0)));
    s.views = rt.state.views.clone();
    s.views.folded = false;
    assert_eq!(texts(&app(s, (1040.0, 900.0))), usual);
}

/// A page that is chosen while it is open goes back to its top.
#[test]
fn the_open_page_goes_to_its_top() {
    let mut rt = app(machine(Hub::Monitor), (1040.0, 700.0));
    rt.poll = Some(atmos::live::poll);
    let down = |rt: &mut Runtime<AppState>| {
        rt.wheel(700.0, 400.0, -500.0);
        settle(rt);
        assert!(rt.state.scroll.at.get()[0] > 400.0);
    };
    down(&mut rt);
    press(&mut rt, "nav-monitor");
    assert_eq!((rt.state.scroll.at.get()[0], rt.state.active_hub), (0.0, Hub::Monitor));
    down(&mut rt);
    for of_the_breadcrumb in ["page-menu", "page-monitor"] {
        press(&mut rt, of_the_breadcrumb);
        settle(&mut rt);
    }
    assert_eq!(rt.state.scroll.at.get()[0], 0.0);
    // By the search too, but what it finds on the page is gone to instead.
    down(&mut rt);
    press(&mut rt, "search");
    write(&mut rt, "monitor");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(rt.state.scroll.at.get()[0], 0.0);
    // It isn't one more page to go back from.
    assert!(rt.state.trail.behind.is_empty());
}

/// The page that another start of Atmos asks for is opened as from the sidebar. What is typed in a dialog isn't
/// lost for it: the page waits until that is closed.
#[test]
fn another_start_turns_the_window_to_its_page() {
    let mut rt = app(machine(Hub::Environment), (1040.0, 900.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    let call = |rt: &mut Runtime<AppState>, hub| {
        rt.state.goal = hub;
        rt.invalidate();
        settle(rt);
    };
    press(&mut rt, "environment.set button");
    write(&mut rt, "EDITOR");
    call(&mut rt, Some(Goal::Page(Hub::Sound)));
    assert_eq!((rt.state.active_hub, rt.state.typed("dialog-name")), (Hub::Environment, "EDITOR"));
    press(&mut rt, "dialog-cancel");
    settle(&mut rt);
    assert_eq!((rt.state.active_hub, rt.state.goal.is_none()), (Hub::Sound, true));

    // Tab goes on from the start of that page, wherever the keyboard was.
    let on = |rt: &Runtime<AppState>| rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
    for from in ["", "live", "page-menu"] {
        call(&mut rt, Some(Goal::Page(Hub::Accounts)));
        if !from.is_empty() {
            press(&mut rt, from);
            key(&mut rt, Key::Escape);
            settle(&mut rt);
            assert_eq!(on(&rt).as_deref(), Some(from));
        }
        call(&mut rt, Some(Goal::Page(Hub::Sound)));
        key(&mut rt, Key::Tab);
        settle(&mut rt);
        assert_eq!(on(&rt).as_deref(), Some("audio.output-trigger"), "from {from:?}");
    }
    rt.state.trail.behind.truncate(1);

    // Over a search, too, and the way back leads to where the window was.
    key(&mut rt, Key::Text("/".into()));
    write(&mut rt, "night light");
    call(&mut rt, Some(Goal::Page(Hub::Power)));
    assert_eq!((rt.state.active_hub, rt.state.search.query.as_str()), (Hub::Power, ""));
    rt.key(KeyEvent { key: Key::Left, mods: Mods { alt: true, ..Mods::default() } });
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Sound);

    // Without a page, or on the one that is open, it stays as it is.
    for asked in [None, Some(Goal::Page(Hub::Sound))] {
        call(&mut rt, asked.clone());
        assert_eq!((rt.state.active_hub, rt.state.trail.behind.len()), (Hub::Sound, 1), "{asked:?}");
    }

    // A search starts over what was typed before, with the keyboard after its words. The page stays.
    for (words, typed, first) in
        [("night", " light", Some("Night light")), ("", "volume", Some("Volume")), ("", "", None)]
    {
        press(&mut rt, "page-menu");
        call(&mut rt, Some(Goal::Search(words.into())));
        assert!(rt.state.overlay.is_none() && rt.state.search.open, "{words}");
        if !typed.is_empty() {
            write(&mut rt, typed);
            settle(&mut rt);
        }
        assert_eq!(rt.state.search.query, format!("{words}{typed}"));
        let shown = texts(&rt);
        assert!(first.is_none_or(|first| shown.iter().any(|t| t == first)), "{first:?} in {shown:?}");
        assert_eq!(rt.state.active_hub, Hub::Sound);
    }
}

/// The page in the breadcrumb opens a menu of those beside it, with the mouse and from the keyboard, also without the
/// service. Input is called like its group, and has one name for both.
#[test]
fn the_breadcrumb_leads_to_the_other_pages_of_its_group() {
    let shown = |rt: &Runtime<AppState>, path_end: &str| {
        rt.elements().iter().filter(|e| !e.exiting && e.path.ends_with(path_end)).count()
    };
    let is_open = |rt: &Runtime<AppState>| shown(rt, "/pages-menu") > 0;
    for width in [560.0, 1040.0] {
        let mut rt = app(machine(Hub::Sound), (width, 720.0));
        rt.on_key = Some(atmos::ui::on_key);
        rt.poll = Some(atmos::live::poll);
        settle(&mut rt);
        let title = rect_of(&rt, "/active-hub-label");
        press(&mut rt, "page-menu");
        settle(&mut rt);
        assert!(is_open(&rt));
        // It hangs from what it changes, which is the page and not the group.
        let [menu, trigger] = ["/pages-menu", "/page-menu"].map(|end| rect_of(&rt, end)[0]);
        assert!((menu - trigger).abs() < 1.0 && title[0] > trigger, "{width}: {menu}, {trigger}, {title:?}");
        assert_eq!((shown(&rt, "/page-sound/check"), shown(&rt, "/check")), (1, 1));
        assert_eq!(rect_of(&rt, "/active-hub-label"), title, "it moved");
        press(&mut rt, "page-disks");
        settle(&mut rt);
        assert!(!is_open(&rt));
        assert_eq!((rt.state.active_hub, rt.state.trail.behind.len()), (Hub::Disks, 1));

        // The keyboard is on the open page, and goes on from there.
        rt.state.metrics.lose(Some("the Atmos service stopped"));
        rt.state.gone = Some((0.0, true));
        rt.invalidate();
        settle(&mut rt);
        press(&mut rt, "page-menu");
        settle(&mut rt);
        key(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(!is_open(&rt));
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(is_open(&rt), "it closes without the service");
        // As in any menu, the first shows where it is.
        (0..2).for_each(|_| key(&mut rt, Key::Down));
        key(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!((rt.state.active_hub, is_open(&rt)), (Hub::Network, false));
        let on = rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone());
        assert_eq!(on.as_deref(), Some("page-menu"));
    }

    // Where there is only a dot in the sidebar, the menu has the number.
    let mut rt = app(machine(Hub::Home), (560.0, 720.0));
    let troubles = atmos::pages::troubles(&rt.state);
    assert!(troubles > 0 && shown(&rt, "/count") == 0);
    press(&mut rt, "page-menu");
    settle(&mut rt);
    let count = rt.elements().into_iter().find(|e| e.path.ends_with("/page-sentinel/count")).and_then(|e| e.text);
    assert_eq!((count, shown(&rt, "/count")), (Some(troubles.to_string()), 1));

    let mut rt = app(machine(Hub::Input), (560.0, 720.0));
    let bar = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == "Input").count();
    assert_eq!(bar(&rt), 2, "in the bar and as the title: {:?}", texts(&rt));
    press(&mut rt, "page-menu");
    settle(&mut rt);
    press(&mut rt, "page-keybindings");
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Keybindings);
}

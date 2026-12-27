//! Windows narrower than a page needs, which a tiling desktop makes whatever they were told to be at least.

use rune::{Key, KeyEvent, Mods, Runtime};

use super::{app, key, machine, on_trial, press, rect_of, settle};
use atmos::state::Toast;
use atmos::{AppState, Hub};

const NARROW: f32 = 400.0;
/// What is out of sight then.
const HIDDEN: f32 = 160.0;

fn across(rt: &mut Runtime<AppState>, by: f32) {
    rt.wheel_xy(250.0, 300.0, -by, 0.0);
    settle(rt);
}

/// Whether all of it is in the window from side to side.
fn seen(rt: &Runtime<AppState>, end: &str) -> bool {
    let [x, _, w, _] = rect_of(rt, end);
    x >= -0.5 && x + w <= NARROW + 0.5
}

/// The page is as in the narrowest window that has room for it, and the rest of it is a scroll away.
#[test]
fn a_window_too_narrow_scrolls_sideways() {
    for &hub in Hub::ALL {
        let mut rt = app(machine(hub), (NARROW, 700.0));
        let least = app(machine(hub), (560.0, 700.0));
        let page = rect_of(&rt, "/page");
        let sidebar = rect_of(&rt, "/sidebar-edge");
        assert_eq!(page, rect_of(&least, "/page"), "{hub:?}");
        across(&mut rt, 1000.0);
        let end = rect_of(&rt, "/page");
        assert!((page[0] - end[0] - HIDDEN).abs() < 0.5, "{hub:?}: from {page:?} to {end:?}");
        assert!(end[0] + end[2] <= NARROW, "{hub:?}: {end:?}");
        assert_eq!(rect_of(&rt, "/sidebar-edge"), sidebar, "{hub:?}: the sidebar stays");
        across(&mut rt, -1000.0);
        assert_eq!(rect_of(&rt, "/page"), page, "{hub:?}");
    }
}

/// The wheel alone scrolls the page, as in any window.
#[test]
fn the_page_still_scrolls_down() {
    let mut rt = app(machine(Hub::Appearance), (NARROW, 500.0));
    let [x, ..] = rect_of(&rt, "/page");
    rt.wheel(250.0, 300.0, -200.0);
    settle(&mut rt);
    assert!(rt.state.scroll.at.get()[0] > 100.0);
    assert_eq!(rect_of(&rt, "/page")[0], x);
}

/// Without a wheel for it there is a bar, which can be dragged. It is gone where all fits.
#[test]
fn a_bar_scrolls_it_with_the_mouse() {
    assert!(app(machine(Hub::Home), (560.0, 700.0)).find("across-bar").is_none());
    let mut rt = app(machine(Hub::Home), (NARROW, 700.0));
    let before = rect_of(&rt, "/page")[0];
    assert!(rect_of(&rt, "/across-bar")[0] >= rect_of(&rt, "/sidebar-edge")[0]);
    let (x, y) = (100.0, 700.0 - 5.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for step in 1..=20 {
        rt.pointer_move(x + 10.0 * step as f32, y);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x + 200.0, y);
    settle(&mut rt);
    let after = rect_of(&rt, "/page")[0];
    assert!((before - after - HIDDEN).abs() < 0.5, "from {before} to {after}");
    assert!(rt.find("across-bar").is_some());

    // With more room all of it is there again, from the start.
    rt.set_viewport((700.0, 700.0), 1.0);
    settle(&mut rt);
    assert!(rt.find("across-bar").is_none());
    assert!(rect_of(&rt, "/nav-home")[0] >= 0.0);
}

/// What asks for an answer or tells of a failure can be seen however far it is scrolled, and so can menus.
#[test]
fn what_matters_now_stays_in_sight() {
    let mut s = machine(Hub::Sound);
    on_trial(&mut s);
    let text = "it broke".to_string();
    s.toasts.all.push(Toast { key: "audio.output".into(), hub: Hub::Sound, text, failed: true, until: None });
    let mut rt = app(s, (NARROW, 700.0));
    for by in [0.0, 80.0, 1000.0] {
        across(&mut rt, by);
        for of in ["/toasts", "/trial-keep", "/trial-undo"] {
            assert!(seen(&rt, of), "{of} at {:?} after {by}", rect_of(&rt, of));
        }
    }
    let mut rt = app(machine(Hub::Sound), (NARROW, 700.0));
    across(&mut rt, 1000.0);
    press(&mut rt, "audio.output-trigger");
    assert!(seen(&rt, "/audio.output-menu"), "{:?}", rect_of(&rt, "/audio.output-menu"));
}

/// Whoever gets somewhere with the keyboard sees where.
#[test]
fn the_keyboard_scrolls_to_where_it_is() {
    let mut rt = app(machine(Hub::Sound), (NARROW, 700.0));
    rt.on_key = Some(atmos::ui::on_key);
    let mut reached = 0;
    for _ in 0..40 {
        key(&mut rt, Key::Tab);
        rt.key_up(KeyEvent { key: Key::Tab, mods: Mods::default() });
        settle(&mut rt);
        let on = rt.elements().into_iter().find(|e| e.focused);
        let Some(on) = on.filter(|on| on.rect[2] < NARROW) else { continue };
        reached += 1;
        let [x, _, w, _] = on.rect;
        assert!(x >= -0.5 && x + w <= NARROW + 0.5, "{} is at {:?}", on.path, on.rect);
    }
    assert!(reached > 10, "{reached}");
}

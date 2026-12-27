//! The bar of the small desktop.

use atmos_protocol::view::Sign;
use rune::tok::space;
use rune::{Color, El, col, el, row};

use super::look::Look;

/// None where it is hidden.
pub(super) fn bar(look: &Look) -> Option<El> {
    let (p, thick) = (look.u.p, look.bar()?);
    let bar = if look.is_upright() {
        col().w(thick).h_full().py(space::S2).items_center()
    } else {
        row().w_full().h(thick).px(space::S2).center_y()
    };
    let background = look.text("bar.background");
    let bar = bar.key("bar").gap(space::S1).children(on_it(look, background == Some("none")));
    Some(match background {
        Some("none") => bar,
        // Omarchy lays 35% of its color over what is behind it, blurred and dimmed to 75%. In one layer that is this.
        Some("glassy") => {
            let blur = if look.is_sharp() { 0.0 } else { 4.0 };
            bar.fill(p.sidebar.mix(Color::BLACK, 0.32).alpha(0.51)).backdrop_blur(blur)
        }
        _ => bar.fill(p.sidebar),
    })
}

/// What is on it: a mark for each widget in its place, or only the workspaces where atmosd doesn't say more.
fn on_it(look: &Look, clear: bool) -> Vec<El> {
    let upright = look.is_upright();
    let Some([begin, middle, end]) = &look.of.bar else { return workspaces(look, clear) };
    let part = |key: &'static str, signs: &[Sign]| {
        let part = if upright { col().w_full().items_center() } else { row().h_full().center_y() };
        part.key(key)
            .gap(space::S1)
            .children(signs.iter().flat_map(|sign| marks(look, sign, clear)).collect::<Vec<_>>())
    };
    // The others share what is left alike, so that the middle one is in the middle.
    let side = |part: El| if upright { part.h(0.0).grow(1.0) } else { part.w(0.0).grow(1.0) };
    vec![side(part("begin", begin)), part("middle", middle), side(part("end", end)).justify_end()]
}

fn marks(look: &Look, sign: &Sign, clear: bool) -> Vec<El> {
    let one = |long, short| vec![mark(look, &sign.of, [long, short], clear)];
    match &*sign.kind {
        "workspaces" => workspaces(look, clear),
        "words" => one(30.0, 4.0),
        "word" => one(14.0, 4.0),
        _ => one(5.0, 5.0),
    }
}

fn workspaces(look: &Look, clear: bool) -> Vec<El> {
    let one = |i: usize| {
        let dot = mark(look, &format!("ws-{i}"), [if i == 0 { 12.0 } else { 5.0 }, 5.0], clear);
        if i == 0 { dot.fill(look.u.p.accent) } else { dot }
    };
    (0..4).map(one).collect()
}

fn mark(look: &Look, key: &str, [long, short]: [f32; 2], clear: bool) -> El {
    let p = look.u.p;
    let (w, h) = if look.is_upright() { (short, long) } else { (long, short) };
    let mark = el().key(key).size(w, h).radius(short / 2.0).fill(p.t.text_secondary);
    // Omarchy looks for a color that can be read on the wallpaper. This can be seen on any.
    if clear { mark.outline(1.0, 0.0, p.sidebar.alpha(0.4)) } else { mark }
}

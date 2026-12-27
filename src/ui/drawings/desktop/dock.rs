//! The dock of the small desktop.

use rune::{El, col, el, row};

use super::SCALE;
use super::look::Look;
use crate::ui::kit::app_icon;

/// The dock over the windows, beside a bar that is at the same edge. It is faint while it hides, to show where it would
/// come out.
pub(super) fn dock(look: &Look) -> Option<El> {
    let shown = look.text("dock.visibility").filter(|shown| *shown != "off")?;
    let position = look.text("dock.position").filter(|_| !look.of.dock.is_empty())?;
    let upright = matches!(position, "left" | "right");
    let shelf = shelf(look, upright).opacity(if shown == "always" { 1.0 } else { 0.4 });
    let beside = look.bar().filter(|_| look.position() == position);
    let edge = 2.0 + beside.unwrap_or(0.0);
    let layer = if upright { row().center_y() } else { col().items_center() };
    let layer = layer.key("dock").absolute(0.0, 0.0).w_full().h_full().a11y_hidden();
    let layer = match position {
        "top" => layer.pt(edge),
        "left" => layer.pl(edge),
        "right" => layer.justify_end().pr(edge),
        _ => layer.justify_end().pb(edge),
    };
    Some(layer.child(shelf))
}

/// The apps in it, as large as Omarchy has them.
fn shelf(look: &Look, upright: bool) -> El {
    let p = look.u.p;
    let (icon, around) = (36.0 * SCALE, 6.0 * SCALE);
    let place = |i: usize| el().key(format!("app-{i}")).size(icon, icon);
    let app = |(i, file): (usize, &String)| {
        app_icon(look.u.s, file, place(i)).unwrap_or_else(|| place(i).radius(3.5).fill(p.t.text_secondary))
    };
    let shelf = if upright { col() } else { row() };
    let shelf = shelf.key("shelf").gap(2.0 * around).padding(around).radius(4.0);
    let shelf = shelf.children(look.of.dock.iter().enumerate().map(app));
    // There are windows here, for which an automatic one is glassy.
    if look.text("dock.background") == Some("none") {
        return shelf;
    }
    let shelf = shelf.fill(p.raised.alpha(0.8)).border(1.0, p.text_tertiary.alpha(0.6));
    shelf.backdrop_blur(if look.is_sharp() { 0.0 } else { 6.0 })
}

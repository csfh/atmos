//! The star that makes a page a favorite.

use atmos_protocol::{Hub, Shortcut};
use rune::{El, Side, icon, row};

use super::tips::{TIP_DELAY, tipped, tipped_with};
use super::{CONTROL, Pressed, Ringed, Ui};
use crate::state::AppState;
use crate::theme::radius;
use crate::ui::icons;

/// What making a page a favorite is called, or no longer.
pub fn star_words(u: &Ui, hub: Hub) -> &'static str {
    if u.s.is_starred(hub) { "Remove from Favorites" } else { "Add to Favorites" }
}

/// The button that makes a page a favorite, or no longer. Among others it says which page, `of`. The one
/// for the open page has a shortcut.
pub fn star(u: &Ui, hub: Hub, key: &str, of: Option<&str>) -> El {
    let (p, on) = (u.p, u.s.is_starred(hub));
    let says = star_words(u, hub);
    let (glyph, color) = if on { (&icons::STAR_FILL, p.accent_text) } else { (&icons::FAVORITES, p.t.text_secondary) };
    let button = row()
        .key(key)
        .size(CONTROL, CONTROL)
        .center()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(of.map_or(says.into(), |of| format!("{says}: {of}")))
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.92)
        .pressed(move |s: &mut AppState| s.toggle_favorite(hub))
        .child(icon(glyph, 16.0).key("star").color(color).group_color(if on { p.accent_text } else { p.t.text }));
    let button = u.served(key, button);
    let how = (Side::Bottom, TIP_DELAY);
    match of {
        Some(_) => tipped(u, button, key, says, how),
        None => tipped_with(u, button, key, says, Shortcut::Favorite.keys(), how),
    }
}

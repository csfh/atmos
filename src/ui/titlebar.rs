//! The bar over the page.

use std::f32::consts::PI;

use rune::tok::space;
use rune::{Color, El, Side, el, icon, row};

use super::kit::{self, Pressed, TIP_DELAY, Ui, star, tipped_with};
use super::sidebar::fold;
use super::{BAR, crumbs, icons, service};
use crate::metrics::Turn;
use crate::pages::Shortcut;
use crate::state::{AppState, can_be_favorite};
use crate::theme::radius;
use crate::ui::kit::Ringed as _;

pub(super) fn titlebar(u: &Ui) -> El {
    let s = u.s;
    let hub = s.active_hub;
    // The star shows it, but the focus is elsewhere.
    let starred = match (s.page.told_star, s.is_starred(hub)) {
        (false, _) => s.arrival.told.as_str(),
        (true, true) => "Added to Favorites",
        (true, false) => "Removed from Favorites",
    };
    row()
        .key("titlebar")
        .h(BAR)
        .w_full()
        .px(space::S3)
        .center_y()
        .justify_between()
        .window_drag()
        .child(
            row()
                .key("way")
                .center_y()
                .children((!s.sidebar.narrow.get()).then(|| fold(u)))
                .child(way(u, false))
                .child(way(u, true))
                .child(el().key("gap").w(2.0))
                .child(crumbs::breadcrumb(u)),
        )
        // What is always there is last, so that it stays where it is from page to page. Some have no star.
        .child(
            row()
                .key("tools")
                .gap(space::S2)
                .center_y()
                .children(changes(u))
                .children(can_be_favorite(hub).then(|| star(u, hub, "favorite", None)))
                .child(service::status(u))
                .child(kit::heard(starred.into())),
        )
}

/// A button that has nothing left to do for now. If it was just pressed the keyboard stays on it, rather
/// than start over at the top of the window. Else Tab goes past it.
fn spent(u: &Ui, key: &str, button: El) -> El {
    // The other way around it would never have the focus.
    button.disabled(true).focusable(u.s.focus.key.as_deref() == Some(key)).ringed(u.p, key)
}

/// The button that goes back, or `on` again. It keeps its place while there is nowhere to go.
pub(super) fn way(u: &Ui, on: bool) -> El {
    let p = u.p;
    let (key, word, to) =
        if on { ("forward", "Forward", &u.s.trail.ahead) } else { ("back", "Back", &u.s.trail.behind) };
    let glyph = |c: Color| icon(&icons::CHEVRON, 18.0).key("icon").icon_rotation(if on { 0.0 } else { PI }).color(c);
    let button = row().key(key).size(28.0, 28.0).center().radius(p.corner(radius::CONTROL)).role("button");
    let Some(visit) = to.last() else {
        return spent(u, key, button.label(word)).child(glyph(p.text_tertiary).opacity(0.5));
    };
    let said = format!("{word} to {}", visit.hub.label());
    let button = button
        .label(said.clone())
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed(move |s: &mut AppState| {
            s.go_back(on);
            s.note_focus(Some(key));
        })
        .child(glyph(p.t.text_secondary).group_color(p.t.text));
    let shortcut = if on { Shortcut::Forward } else { Shortcut::Back }.keys();
    tipped_with(u, button, key, &said, shortcut, (Side::Bottom, TIP_DELAY))
}

/// The buttons that undo the last change and make it again, once there was one. Both keep their place, as the ones
/// that go from page to page.
pub(super) fn changes(u: &Ui) -> Option<El> {
    let (back, forth) = (u.s.next_over(Turn::Undo), u.s.next_over(Turn::Redo));
    if back.is_none() && forth.is_none() {
        return None;
    }
    let button = |turn: Turn, what: Option<String>| {
        let (key, glyph, word, shortcut) = match turn {
            Turn::Redo => ("make-again", &icons::REDO, "Redo", Shortcut::Redo.keys()),
            _ => ("take-back", &icons::UNDO, "Undo", Shortcut::Undo.keys()),
        };
        // It would only fail.
        let Some(what) = what.filter(|_| !u.s.alone()) else {
            let button =
                row().key(key).size(28.0, 28.0).center().radius(u.p.corner(radius::CONTROL)).role("button").label(word);
            let glyph = icon(glyph, 14.0).key("icon").color(u.p.text_tertiary).opacity(0.5).a11y_hidden();
            return spent(u, key, button).child(glyph);
        };
        let said = format!("{word}: {what}");
        let button = kit::icon_button(u.p, key, glyph, &said, 28.0).pressed(move |s: &mut AppState| {
            s.go_over(turn);
            s.note_focus(Some(key));
        });
        tipped_with(u, button, key, &said, shortcut, (Side::Bottom, TIP_DELAY))
    };
    // Fading out, they would be pushed over the star beside them.
    Some(
        row()
            .key("changes")
            .transition(kit::gives_way())
            .child(button(Turn::Undo, back))
            .child(button(Turn::Redo, forth)),
    )
}

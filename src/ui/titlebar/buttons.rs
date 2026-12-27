//! The buttons that go from page to page, and those that go over the last changes. They keep their places while there
//! is nothing for them to do.

use std::f32::consts::PI;

use atmos_protocol::Shortcut;
use rune::{Color, El, Icon, Side, icon, row};

use crate::feed::Turn;
use crate::state::AppState;
use crate::theme::radius;
use crate::ui::icons;
use crate::ui::kit::{self, Pressed, Ringed, TIP_DELAY, Ui, tipped_with};

fn button(u: &Ui, key: &str) -> El {
    row().key(key).size(28.0, 28.0).center().radius(u.p.corner(radius::CONTROL)).role("button")
}

/// A button that has nothing left to do for now. If it was just pressed the keyboard stays on it, rather
/// than start over at the top of the window. Else Tab goes past it.
fn spent(u: &Ui, key: &str, button: El) -> El {
    // The other way around it would never have the focus.
    button.disabled(true).focusable(u.s.focus.key.as_deref() == Some(key)).ringed(u.p, key)
}

/// The button that goes back, or `on` again.
pub(super) fn way(u: &Ui, on: bool) -> El {
    let p = u.p;
    let (key, word, to, shortcut) = match on {
        true => ("forward", "Forward", &u.s.trail.ahead, Shortcut::Forward),
        false => ("back", "Back", &u.s.trail.behind, Shortcut::Back),
    };
    let glyph = |c: Color| icon(&icons::CHEVRON, 18.0).key("icon").icon_rotation(if on { 0.0 } else { PI }).color(c);
    let button = button(u, key);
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
    tipped_with(u, button, key, &said, shortcut.keys(), (Side::Bottom, TIP_DELAY))
}

/// The buttons that undo the last change and make it again, once there was one.
pub(super) fn changes(u: &Ui) -> Option<El> {
    let (back, forth) = (u.s.next_over(Turn::Undo), u.s.next_over(Turn::Redo));
    let any = back.is_some() || forth.is_some();
    // Fading out, they would be pushed over the star beside them.
    let both = || row().key("changes").transition(kit::gives_way());
    any.then(|| both().child(over(u, Turn::Undo, back)).child(over(u, Turn::Redo, forth)))
}

fn over(u: &Ui, turn: Turn, what: Option<&str>) -> El {
    let (key, glyph, word, shortcut): (_, &'static Icon, _, _) = match turn {
        Turn::Undo => ("take-back", &icons::UNDO, "Undo", Shortcut::Undo),
        Turn::Redo => ("make-again", &icons::REDO, "Redo", Shortcut::Redo),
    };
    // Without atmosd it would only fail.
    let Some(what) = what.filter(|_| !u.s.alone()) else {
        let glyph = icon(glyph, 14.0).key("icon").color(u.p.text_tertiary).opacity(0.5).a11y_hidden();
        return spent(u, key, button(u, key).label(word)).child(glyph);
    };
    let said = format!("{word}: {what}");
    let button = kit::icon_button(u.p, key, glyph, &said, 28.0).pressed(move |s: &mut AppState| {
        s.go_over(turn);
        s.note_focus(Some(key));
    });
    tipped_with(u, button, key, &said, shortcut.keys(), (Side::Bottom, TIP_DELAY))
}

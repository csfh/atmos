//! Tiles.

use atmos_protocol::view::Place;
use rune::tok::space;
use rune::{El, Icon, col, el, icon, row, text};

use super::skeletons::skeleton_line;
use super::surfaces::{card, icon_badge};
use super::tips::told_whole;
use super::{Pressed, ROW_PAD, Ringed, Ui};
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::icons;

/// An icon, a name and a state. The labels are hidden from screen readers: the caller labels the
/// tile as a whole. Without a state it is being read.
pub fn tile(u: &Ui, key: &str, glyph: &'static Icon, label: &str, on: bool, state: Option<&str>) -> El {
    let p = u.p;
    let state = match state {
        None => skeleton_line(p, "state", type_::CAPTION, 40.0),
        Some(state) => {
            let words = text(state).font(type_::CAPTION).color(p.t.text_secondary).truncate();
            told_whole(u, words, &format!("{key} state"), state, type_::CAPTION)
        }
    };
    let labels = col()
        .key("labels")
        .a11y_hidden()
        .grow(1.0)
        .min_w(0.0)
        .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
        .child(state);
    card(p).key(key).child(
        row().key("tile").h(54.0).px(ROW_PAD).gap(space::S3).center_y().child(icon_badge(p, glyph, on)).child(labels),
    )
}

pub const TILE_PAD: f32 = 14.0;

/// One vital: what it is, how much, and `visual` under it. `caption` puts the number in context.
/// What there is none of is being read. With somewhere to lead `to`, it is a button that says all of it.
pub fn stat_tile(
    u: &Ui,
    (key, to): (&'static str, Option<Place>),
    label: &str,
    value: Option<String>,
    caption: Option<String>,
    visual: El,
) -> El {
    let p = u.p;
    let name = label.to_string();
    let about = [value.as_deref(), caption.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    // What it is about may depend on what the machine has.
    let label = match label {
        "" => skeleton_line(p, "label", type_::LABEL, 64.0),
        label => text(label).key("label").font(type_::LABEL).color(p.t.text_secondary),
    };
    let value = match value {
        None => skeleton_line(p, "value", type_::METRIC, 64.0),
        Some(value) => text(value).key("value").font(type_::METRIC).color(p.t.text),
    };
    let caption = match caption {
        None => skeleton_line(p, "caption", type_::CAPTION, 112.0),
        Some(caption) => {
            let words = text(&*caption).font(type_::CAPTION).color(p.t.text_secondary).truncate();
            told_whole(u, words, &format!("{key} caption"), &caption, type_::CAPTION)
        }
    };
    let tile = card(p).key(key).padding(TILE_PAD).gap(2.0);
    let visual = el().key("visual").w_full().my(6.0).child(visual);
    let Some(to) = to else { return tile.child(label).child(value).child(visual).child(caption) };
    let chevron = icon(&icons::CHEVRON, 14.0).key("chevron").color(p.text_tertiary);
    let head = row().key("head").w_full().justify_between().center_y().child(label).child(chevron);
    tile.role("button")
        .label(name)
        .description(about)
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.98)
        .pressed(move |s: &mut AppState| s.lead(&to, key))
        .children([head, value, visual, caption].map(El::a11y_hidden))
}

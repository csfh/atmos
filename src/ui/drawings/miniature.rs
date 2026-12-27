//! A theme as a small window that is painted in its colors.

use atmos_protocol::view::Choice;
use rune::{Color, El, col, el, row};

use super::gallery::no_picture;
use crate::theme::{Paint, Palette, radius};
use crate::ui::icons;
use crate::ui::kit::Ui;

pub(super) fn miniature(u: &Ui, theme: &Choice) -> El {
    let p = u.p;
    let preview = row().key("preview").w_full().h(72.0).radius(p.corner(radius::CONTROL));
    let preview = preview.border(p.hair, p.t.card_border);
    let known = theme.colors.as_ref().filter(|of| !of.background.is_empty() && !of.foreground.is_empty());
    let Some(colors) = known else {
        // It doesn't say which colors it has, so none are made up.
        return preview.fill(p.t.control_track).center().child(no_picture(p, &icons::APPEARANCE));
    };
    let q = Paint::new(Palette::of(colors), false, 1.0 / p.hair).round_as(p);
    let line = |key: &'static str, w: f32, c: Color| el().key(key).size(w, 4.0).radius(2.0).fill(c);
    let side = col()
        .key("side")
        .w(34.0)
        .h_full()
        .fill(q.sidebar)
        .px(7.0)
        .pt(10.0)
        .gap(6.0)
        .child(line("s1", 20.0, q.accent))
        .child(line("s2", 16.0, q.t.control_off))
        .child(line("s3", 18.0, q.t.control_off));
    let card = el().key("mcard").w_full().grow(1.0).radius(p.corner(4.0)).fill(q.t.card);
    let main = col()
        .key("main")
        .grow(1.0)
        .padding(10.0)
        .gap(7.0)
        .child(line("m1", 44.0, q.t.text))
        .child(line("m2", 64.0, q.t.text_secondary))
        .child(card.border(p.hair, q.t.card_border));
    preview.fill(q.t.bg).clip_rounded(p.corner(radius::CONTROL)).child(side).child(main)
}

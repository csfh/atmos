//! What the memory is used for.

use atmos_protocol::view::{InMemory, Part};
use rune::tok::space;
use rune::{El, el, row, text};

use super::{UNKNOWN, line, told};
use crate::theme::type_;
use crate::ui::kit::{LIVE, Ui, card, stepped};

pub(super) fn memory(u: &Ui, of: &InMemory) -> El {
    let p = u.p;
    let used = of.used.clamp(0.0, 1.0) as f32;
    let bar = p.track(el()).key("bar").w_full().h(14.0).radius(p.corner(4.0)).clip_rounded(p.corner(4.0)).motion(LIVE);
    let bar = bar.child(el().key("used").w_frac(stepped(used)).h(14.0).fill(p.level(used)));
    let legend = row().key("legend").gaps(space::S1, space::S6).flex_wrap();
    let legend = legend.children(of.parts.iter().map(|part| entry(u, part, used)));
    card(p).key("memory-card").padding(14.0).gap(space::S3).child(bar).child(legend)
}

fn entry(u: &Ui, of: &Part, used: f32) -> El {
    let p = u.p;
    // What has a color is a part of the bar.
    let color = match &*of.kind {
        "used" => Some(p.level(used)),
        "free" => Some(p.t.control_track),
        _ => None,
    };
    let dot = |color| el().key("dot").size(8.0, 8.0).radius(p.corner(2.0)).fill(color).a11y_hidden();
    // The rest of the bar is nearly as light as the card.
    let edge = |dot: El| if of.kind == "free" { dot.border(p.hair, p.t.control_off) } else { dot };
    // As wide with every reading, so that nothing beside it moves, and a narrow card has no line more with a large one.
    let widest = if color.is_some() { "88.8 GB" } else { "888.8 GB of 888.8 GB" };
    let widest = rune::text::advance(widest, type_::VALUE).ceil();
    let value = line(p, "value", told(u, &of.value, UNKNOWN), type_::VALUE, p.t.text, widest).min_w(widest);
    row()
        .key(&*of.kind)
        .gap(6.0)
        .center_y()
        .children(color.map(dot).map(edge))
        .child(text(&*of.label).key("label").font(type_::HINT).color(p.t.text_secondary))
        .child(if color.is_none() { value.truncate().max_w(widest) } else { value })
}

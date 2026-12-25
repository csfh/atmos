//! What the memory is used for.

use rune::tok::space;
use rune::{Color, El, el, row, text};

use super::{line, read};
use crate::metrics::{Metric, Value};
use crate::pages;
use crate::theme::type_;
use crate::ui::kit::{LIVE, Ui, card, stepped};

pub(super) fn memory(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let share = (s.metrics.number(Metric::MemoryUsage).unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32;
    let widest = rune::text::advance("88.8 GB", type_::VALUE).ceil();
    // What has a color is a part of the bar.
    let entry = |key: &'static str, color: Option<Color>, label: &str, value, widest: f32| {
        let dot = |color| el().key("dot").size(8.0, 8.0).radius(p.corner(2.0)).fill(color).a11y_hidden();
        // The rest of the bar is nearly as light as the card.
        let edge = |dot: El| if key == "free" { dot.border(p.hair, p.t.control_off) } else { dot };
        // As wide with every reading, so that nothing beside it moves.
        let value = line(p, "value", value, type_::VALUE, p.t.text, widest);
        row()
            .key(key)
            .gap(6.0)
            .center_y()
            .children(color.map(dot).map(edge))
            .child(text(label).key("label").font(type_::HINT).color(p.t.text_secondary))
            .child(if key == "swap" { value.truncate().min_w(widest).max_w(widest) } else { value.min_w(widest) })
    };
    // How much there is in all is told as text. Both of these are from the same reading.
    let free = match (s.metrics.number(Metric::MemoryUsed), s.metrics.number(Metric::MemoryUsage)) {
        (Some(used), Some(share)) if share > 0.0 => {
            let free = used * (100.0 - share).max(0.0) / share;
            Some(pages::write(Metric::MemoryUsed, &Value::Number(free)))
        }
        // Why there is none is the same for both.
        (None, _) => read(u, Metric::MemoryUsed),
        _ => read(u, Metric::MemoryUsage),
    };
    // No part of the bar shows how much of it that is.
    let total = s.metrics.text(Metric::MemorySwapTotal);
    let swap = match read(u, Metric::MemorySwapUsed) {
        Some(_) if u.reading(Metric::MemorySwapTotal) => None,
        used => used.map(|used| total.map_or(used.clone(), |total| format!("{used} of {total}"))),
    };
    // For any amount, or a narrow card would have a line less with a small one.
    let wider = rune::text::advance("888.8 GB of 888.8 GB", type_::VALUE).ceil();
    let bar = p.track(el()).key("bar").w_full().h(14.0).radius(p.corner(4.0)).clip_rounded(p.corner(4.0)).motion(LIVE);
    let legend = row()
        .key("legend")
        .gaps(space::S1, space::S6)
        .flex_wrap()
        .child(entry("used", Some(p.level(share)), "In use", read(u, Metric::MemoryUsed), widest))
        .child(entry("free", Some(p.t.control_track), "Free", free, widest))
        .child(entry("swap", None, "Swap in use", swap, wider));
    card(p)
        .key("memory-card")
        .padding(14.0)
        .gap(space::S3)
        .child(bar.child(el().key("used").w_frac(stepped(share)).h(14.0).fill(p.level(share))))
        .child(legend)
}

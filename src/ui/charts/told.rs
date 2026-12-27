//! What a chart tells beside the pointer: all of its values at that time.

use atmos_protocol::view::Plot;
use rune::tok::space;
use rune::{El, col, el, row, text};

use super::ago::{ago, ago_width};
use super::card::Chart;
use super::pointed::Pointed;
use crate::theme::type_;
use crate::ui::kit::floating;

impl Chart<'_> {
    pub(super) fn told(&self, plot: &Plot, at: &Pointed) -> El {
        let p = self.u.p;
        let secondary =
            |key: &'static str, words: &str| text(words).key(key).font(type_::HINT).color(p.t.text_secondary);
        let named = plot.lines.iter().zip(&at.values).enumerate().map(|(i, (line, value))| {
            // The name of a lone one is right above it.
            let name = if self.is_single() { "Average" } else { &line.name };
            (name, self.color(i), value.map_or("—", |value| &value.says))
        });
        let highest = at.peak().map(|peak| ("Highest", p.accent.alpha(0.35), peak));
        let rows = named.chain(highest).enumerate().map(|(i, (name, color, value))| {
            row()
                .key(format!("at-{i}"))
                .w_full()
                .gap(space::S2)
                .center_y()
                .child(self.dot(color))
                .child(secondary("name", name))
                .child(el().key("space").grow(1.0).min_w(space::S2))
                .child(text(value).key("value").font(type_::VALUE).color(p.t.text))
        });
        let none = at.values.iter().all(Option::is_none);
        floating(p, col().key("chart-tip"))
            .fill(p.menu)
            .min_w((ago_width(plot) + 20.0).max(128.0))
            .px(10.0)
            .py(space::S2)
            .gap(space::S1)
            .a11y_hidden()
            .child(text(ago(plot, at.time)).key("when").font(type_::STRONG).color(p.t.text))
            .children(none.then(|| secondary("nothing", "Nothing recorded")))
            .children(rows.filter(|_| !none))
    }
}

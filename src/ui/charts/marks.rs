//! The marks on a plot, where the pointer or the keyboard is.

use atmos_protocol::view::Plot;
use rune::{Align, Color, El, Side, Vec2, col, el, row, text};

use super::card::Chart;
use super::pointed::{Pointed, across};
use super::{HEIGHT, height_of};
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::kit::pops;

/// What marks a line where the pointer is.
const DOT: f32 = 9.0;

/// Where a chart has the time that another one is pointed at, so that they can be compared.
pub(super) fn pointed_beside(s: &AppState, metric: &str, plot: &Plot) -> Option<f32> {
    let (of, x) = s.charts.hovered.as_ref().filter(|(of, _)| of != metric && s.overlay.is_none())?;
    let there = s.feed.chart(of)?;
    let time = there.from + (f64::from(*x) * (there.to - there.from) as f64).round() as i64;
    let x = across(plot, time);
    // Those that were asked for a moment later end a moment later.
    (-0.01..=1.01).contains(&x).then_some(x.clamp(0.0, 1.0) as f32)
}

impl Chart<'_> {
    /// Marks the time that the pointer or the keyboard is at, in this chart or in another. With it is what is heard.
    pub(super) fn marks(&self, plot: &Plot, width: f32) -> (Vec<El>, Option<String>) {
        let (s, p, metric) = (self.u.s, self.u.p, &*self.item.metric);
        let (mut marks, mut spoken) = (Vec::new(), None);
        let hovered = s.charts.hovered.as_ref().filter(|(of, _)| of == metric && s.overlay.is_none());
        if let Some((_, x)) = hovered {
            let pointed = Pointed::at(plot, *x);
            if s.charts.by_keys {
                spoken = Some(pointed.said(plot, &self.item.label));
            }
            let cross = format!("{} cross", self.key);
            marks.extend(self.marked(plot, &pointed, &cross, p.t.text_secondary, width));
            let told = pops(self.told(plot, &pointed), Vec2::new(0.0, 0.5), 0.0);
            self.u.layer.borrow_mut().push(told.anchored(cross, Side::Right, Align::Center, 10.0));
        }
        if let Some(x) = pointed_beside(s, metric, plot) {
            let pointed = Pointed::at(plot, x);
            let key = format!("{} then", self.key);
            marks.extend(self.marked(plot, &pointed, &key, p.t.text_secondary.alpha(0.4), width));
            marks.extend(self.tag(plot, &pointed, width));
        }
        (marks, spoken)
    }

    /// A line across the plot, which gets this key, and a dot on each line of the chart.
    fn marked(&self, plot: &Plot, at: &Pointed, key: &str, color: Color, width: f32) -> Vec<El> {
        let p = self.u.p;
        let across = at.x * width;
        let cross = el().key(key).absolute((across - 0.5).clamp(0.0, width - 1.0), 0.0).w(1.0).h(HEIGHT);
        let there = at.values.iter().enumerate().filter_map(|(i, value)| Some((i, (*value)?)));
        let dots = there.map(|(i, value)| {
            let r = DOT / 2.0;
            // Whole, also at the edges, where the plot would cut it off.
            let left = (across - r).clamp(0.0, width - DOT);
            let above = (height_of(value.average, plot.top) - r).clamp(0.0, HEIGHT - DOT);
            let dot = el().key(format!("dot-{i}")).size(DOT, DOT).absolute(left, above).radius(r);
            dot.fill(self.color(i)).border(1.5, p.t.card).a11y_hidden()
        });
        std::iter::once(cross.fill(color).a11y_hidden()).chain(dots).collect()
    }

    /// The values alone, beside the marks. The time is told where the pointer is. None in a gap.
    fn tag(&self, plot: &Plot, at: &Pointed, width: f32) -> Option<El> {
        const LINE: f32 = 14.0;
        const PAD: f32 = 6.0;
        /// The dot of a line, with the space beside it.
        const MARK: f32 = 6.0 + 5.0;
        let p = self.u.p;
        let several = !self.is_single();
        let values: Vec<_> = at.values.iter().enumerate().filter_map(|(i, value)| Some((i, (*value)?))).collect();
        let first = values.first()?.1;
        let wide = |says: &str| rune::text::advance(says, type_::CAPTION).ceil();
        let longest = values.iter().map(|(_, value)| wide(&value.says)).fold(0.0, f32::max);
        let (w, h) = (longest + 2.0 * PAD + if several { MARK } else { 0.0 }, LINE * values.len() as f32 + PAD);
        let away = DOT / 2.0 + 4.0;
        let across = at.x * width;
        let left = if across + away + w <= width { across + away } else { (across - away - w).max(0.0) };
        // A lone value is level with its dot.
        let middle = if several { HEIGHT / 2.0 } else { height_of(first.average, plot.top) };
        let above = (middle - h / 2.0).clamp(0.0, (HEIGHT - h).max(0.0));
        let rows = values.into_iter().map(|(i, value)| {
            let dot = || el().key("dot").size(6.0, 6.0).radius(p.corner(2.0)).fill(self.color(i));
            let says = text(&*value.says).key("value").font(type_::CAPTION).color(p.t.text);
            row().key(format!("then-{i}")).h(LINE).gap(MARK - 6.0).center_y().children(several.then(dot)).child(says)
        });
        let tag = col()
            .key("then")
            .absolute(left.round(), above.round())
            .size(w, h)
            .px(PAD)
            .justify_center()
            .radius(p.corner(4.0));
        Some(tag.fill(p.menu).border(p.hair, p.t.card_border).a11y_hidden().children(rows))
    }
}

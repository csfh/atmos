//! The card of a chart: its name, its value now, the plot with its scale and its times, and the legend.

use std::collections::BTreeMap;

use atmos_protocol::view::{Line, Plot};
use rune::tok::space;
use rune::{Align, Color, El, KeyEvent, PointerEvent, Tx, col, el, row, text};

use super::keys::read_on;
use super::lines::draw;
use super::{HEIGHT, WIDTH, height_of};
use crate::feed::{Drawn, Item};
use crate::state::{AppState, safe};
use crate::theme::type_;
use crate::ui::kit::{Ringed, Ui, card, heard, placeholder, told_whole};

/// Room for the scale beside a plot, the same for all so that their times are below each other.
const SCALE: f32 = 60.0;
pub(super) const CARD_PAD: f32 = 14.0;

/// The metric now and its lines over the chosen span. What the pointer or the keyboard is on is told beside it, and the
/// other charts mark what they had then.
pub fn chart(u: &Ui, item: &Item) -> Option<El> {
    let Drawn::Now(now) = &item.drawn else { return None };
    let plot = u.s.feed.chart(&item.metric);
    let chart = Chart { u, item, key: safe(&item.key), now, plot };
    // As high as the one beside it.
    Some(col().key(format!("{} place", chart.key)).w_full().child(chart.card().grow(1.0)))
}

/// A chart that is drawn, with what several of its parts need.
pub(super) struct Chart<'a> {
    pub(super) u: &'a Ui<'a>,
    pub(super) item: &'a Item,
    pub(super) key: String,
    /// What its lines are at now, by their names.
    pub(super) now: &'a BTreeMap<String, String>,
    /// None while it is still to come.
    pub(super) plot: Option<&'a Plot>,
}

impl<'a> Chart<'a> {
    pub(super) fn is_reading(&self) -> bool {
        self.u.awaits(self.plot.is_none())
    }

    /// Why there is nothing to see, if so.
    fn blank(&self) -> Option<&'a str> {
        match self.plot {
            None if self.is_reading() => Some("Reading"),
            None => Some("Couldn't be read"),
            Some(plot) => Some(&*plot.blank).filter(|why| !why.is_empty()),
        }
    }

    pub(super) fn lines(&self) -> &'a [Line] {
        self.plot.map_or(&[], |plot| &plot.lines)
    }

    /// Whether it has no more than one line, which then needs no name.
    pub(super) fn is_single(&self) -> bool {
        self.lines().len() <= 1
    }

    /// The color of a line. A lone one has that of the theme.
    pub(super) fn color(&self, i: usize) -> Color {
        if self.is_single() { self.u.p.accent } else { self.u.p.series(i) }
    }

    pub(super) fn dot(&self, color: Color) -> El {
        el().key("dot").size(8.0, 8.0).radius(self.u.p.corner(2.0)).fill(color)
    }

    /// What a line is at now.
    pub(super) fn latest(&self, name: &str) -> &'a str {
        self.now.get(name).map_or("—", String::as_str)
    }

    fn card(&self) -> El {
        let (s, p) = (self.u.s, self.u.p);
        let (plot, spoken) = self.plot();
        let plot = col().key("over-time").grow(1.0).min_w(0.0).gap(6.0).child(plot).child(self.axis());
        let (label, description) = self.about();
        let (own, metric) = (format!("{} card", self.key), self.item.metric.clone());
        card(p)
            .key(&*own)
            .padding(CARD_PAD)
            .gap(6.0)
            .child(self.head())
            .child(row().key("drawn").w_full().child(self.scale()).child(plot))
            .children(self.legend())
            .role("figure")
            .label(label)
            .description(description)
            .focusable(true)
            .focus_selected(s.charts.last.as_ref() == Some(&metric))
            .ringed(p, &own)
            .on_key(move |s: &mut AppState, ev: &KeyEvent, _: &mut Tx| read_on(s, &metric, ev))
            // Only heard, as the card is only seen.
            .child(heard(spoken.unwrap_or_default()))
    }

    /// What is heard of it as a whole.
    fn about(&self) -> (String, String) {
        let about = match self.plot {
            Some(plot) if !plot.ago.is_empty() => {
                format!("{}, {} until now", self.item.label, plot.ago.to_lowercase())
            }
            _ => self.item.label.clone(),
        };
        if let Some(why) = self.blank() {
            return (format!("{about}. {why}"), String::new());
        }
        let top = self.plot.and_then(|plot| plot.ticks.first()).map_or("", String::as_str);
        let full = if self.item.hint.is_empty() { String::new() } else { format!(". {}", self.item.hint) };
        (about, format!("From 0 to {top}{full}. Use Left and Right to hear its values"))
    }

    fn mark(&self, key: &'static str, label: &str) -> El {
        text(label).key(key).font(type_::CAPTION).color(self.u.p.t.text_secondary)
    }

    /// Its name, and the value for now.
    fn head(&self) -> El {
        let p = self.u.p;
        let named = text(&*self.item.label).key("label").font(type_::STRONG).color(p.t.text);
        let named = if self.item.hint.is_empty() {
            named
        } else {
            // Beside the name, where the value doesn't push it.
            let hint = self.mark("caption", &self.item.hint);
            row().key("measured").gap(space::S2).items_center().child(named).child(hint)
        };
        let value = match self.lines() {
            [] => self.now.get("").map(String::as_str),
            [lone] => Some(self.latest(&lone.name)),
            // Several values have no place here.
            _ => None,
        };
        let which = self.plot.map_or("", |plot| &plot.which);
        // The value changes its length with every reading, and is at its place at once. See `kit::value_box`.
        let head = row().key("head").w_full().gap(space::S3).items_center().justify_between().instant_changes();
        head.child(named)
            .children((!which.is_empty()).then(|| self.mark("caption", which)))
            .children(value.map(|value| text(value).key("value").font(type_::VALUE).color(p.t.text)))
    }

    /// The lines, and what is heard of the time that the keyboard is at.
    fn plot(&self) -> (El, Option<String>) {
        let (u, s, p) = (self.u, self.u.s, self.u.p);
        let frame = el().key(&*self.key).w_full().h(HEIGHT).radius(p.corner(3.0)).clip_rounded(p.corner(3.0));
        // What marks a time is where the pointer is, and doesn't glide after it.
        let frame = if s.charts.hovered.is_some() { frame.instant_changes() } else { frame };
        if self.is_reading() {
            let waits = el().key("reading").w_full().h(HEIGHT);
            return (frame.child(placeholder(p, waits).a11y_hidden()), None);
        }
        if let Some(why) = self.blank() {
            let words = text(why).font(type_::HINT).color(p.t.text_secondary).max_lines(3).align(Align::Center);
            let words = told_whole(u, words, &format!("{} blank", self.key), why, type_::HINT);
            let words = col().key("why").w_full().h(HEIGHT).px(space::S6).center().child(words);
            return (frame.fill(p.t.control_track).child(words), None);
        }
        let Some(plot) = self.plot else { return (frame, None) };
        let grid = [0.0, 0.5, 1.0].map(|share| {
            let line = el().key(format!("grid-{share}")).absolute(0.0, height_of(share, 1.0) - p.hair / 2.0);
            line.w_full().h(p.hair).fill(p.t.text.alpha(0.13)).a11y_hidden()
        });
        let mut shape = rune::shape::Shape::new().view_box(WIDTH, HEIGHT);
        for (i, line) in plot.lines.iter().enumerate() {
            shape = draw(shape, plot, line, self.color(i), self.is_single());
        }
        let lines = el().key("lines").w_full().h(HEIGHT).shape(shape);
        let width = u.cx.layout_with(&self.key, |r| r[2]).unwrap_or(WIDTH).max(1.0);
        let (marks, spoken) = self.marks(plot, width);
        (self.pointed(frame.children(grid).child(lines).children(marks), width), spoken)
    }

    /// Has the plot follow the pointer.
    fn pointed(&self, plot: El, width: f32) -> El {
        let (metric, own) = (self.item.metric.clone(), self.item.metric.clone());
        plot.on_pointer_move_local(move |s: &mut AppState, at: PointerEvent, _: &mut Tx| {
            s.charts.hovered = Some((metric.clone(), (at.x / width).clamp(0.0, 1.0)));
            s.charts.by_keys = false;
        })
        .on_hover_change(move |s: &mut AppState, inside, _| {
            if !inside && !s.charts.by_keys {
                s.charts.hovered.take_if(|(of, _)| *of == own);
            }
        })
    }

    /// When it begins and ends, and the time in the middle.
    fn axis(&self) -> El {
        // As high without them.
        let (ago, half) = self.plot.map_or(("\u{a0}", "\u{a0}"), |plot| (&plot.ago, &plot.half));
        let ends = [("from", ago), ("half", half), ("to", "Now")];
        row().key("axis").w_full().justify_between().children(ends.map(|(key, label)| self.mark(key, label)))
    }

    /// The values at the lines behind the chart, from the top down.
    fn scale(&self) -> El {
        let ticks = self.plot.map_or(&[][..], |plot| &plot.ticks);
        let named = ["top", "middle", "zero"].into_iter().zip(ticks.iter().map(String::as_str).chain(["0"]));
        let scale = col().key("scale").w(SCALE).h(HEIGHT).justify_between().a11y_hidden();
        scale.children(named.filter(|_| !ticks.is_empty()).map(|(key, value)| self.mark(key, value)))
    }
}

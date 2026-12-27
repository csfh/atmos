//! How metrics went over time.

mod lines;
mod plot;
mod reading;
mod scale;
#[cfg(test)]
mod tests;

use rune::tok::space;
use rune::{Align, Color, El, KeyEvent, PointerEvent, Side, Tx, Vec2, col, el, row, text};

use crate::memory::Room;
use crate::metrics::{History, Metric, Reading, State, Unit, Value};
use crate::state::{AppState, Span};
use crate::theme::{LINES, type_};
use crate::ui::kit::{Ringed, Ui, card, floating, grid, heard, placeholder, pops, skeleton_line, told_whole};
use lines::{Line, drawn};
use plot::draw;
use reading::{Pointed, ago, ago_width, pointed_beside, read_on, say};
use scale::{height_of, scale, tick};

const HEIGHT: f32 = 72.0;
const W: f32 = 720.0;

/// Room for the scale beside a plot, the same for all so that their times are below each other.
const SCALE: f32 = 60.0;
const CARD_PAD: f32 = 14.0;

/// Room in a legend for `AMD Radeon RX 6900 XT hot spot 48 °C` and its dot.
const COLUMN: f32 = 250.0;

/// A page of this width has two charts beside each other.
pub const PAIRED: f32 = 980.0;

/// How many charts are beside each other.
fn beside_each_other(u: &Ui) -> usize {
    if u.page >= PAIRED { 2 } else { 1 }
}

/// Charts below each other, or in pairs. Tab stops at one of them, Up and Down go through the others in the
/// order they are read, and Left and Right are for the readings of the one with the focus.
pub fn together(u: &Ui, charts: Vec<El>) -> El {
    grid("charts", beside_each_other(u), charts).role("list").label("Charts").focus_group()
}

/// The metric now and its line over the chosen span. What the pointer or the keyboard is on is told
/// beside it, and the other charts mark what they had then. None for a metric this machine doesn't have.
pub fn chart(u: &Ui, metric: Metric, label: &'static str) -> Option<El> {
    let now = u.s.metrics.get(metric);
    if now.state == State::Unavailable {
        return None;
    }
    let unit = metric.unit().unwrap_or(Unit::Count);
    let history = u.s.metrics.history(metric);
    let (lines, which) = match history {
        Some(Ok(history)) => drawn(u.s, metric, history),
        _ => (Vec::new(), String::new()),
    };
    // Why there is nothing to see, if so.
    let blank = match history {
        None if u.s.alone() => Some("Couldn't be read".into()),
        None => Some("Reading".to_string()),
        Some(Err(reason)) => Some(crate::pages::absent(reason)),
        Some(Ok(_)) if lines.is_empty() => Some("Nothing recorded yet".into()),
        Some(Ok(_)) => None,
    };
    let chart = Chart {
        u,
        metric,
        label,
        key: format!("chart {}", metric.name()),
        now,
        unit,
        history: history.and_then(Result::ok),
        reading: history.is_none() && !u.s.alone(),
        blank,
        top: scale(metric, unit, &lines),
        lines,
        which,
    };
    // As high as the one beside it.
    Some(col().key(format!("{} place", chart.key)).w_full().child(chart.card().grow(1.0)))
}

/// A chart that is drawn, with what several of its parts need.
struct Chart<'a> {
    u: &'a Ui<'a>,
    metric: Metric,
    label: &'static str,
    key: String,
    now: &'a Reading,
    unit: Unit,
    history: Option<&'a History>,
    /// It is still to come.
    reading: bool,
    /// Why there is nothing to see.
    blank: Option<String>,
    /// The highest value that there is room for.
    top: f64,
    lines: Vec<Line<'a>>,
    /// Which of all there are has a line, if not all have one.
    which: String,
}

impl Chart<'_> {
    fn card(&self) -> El {
        let (s, p, metric) = (self.u.s, self.u.p, self.metric);
        let (plot, spoken) = self.plot();
        let plot = col().key("over-time").grow(1.0).min_w(0.0).gap(6.0).child(plot).child(self.axis());
        let about = format!("{}, {} until now", self.label, self.span().ago().to_lowercase());
        let (label, description) = match &self.blank {
            Some(why) => (format!("{about}. {why}"), String::new()),
            None => {
                let full = self.fully().map_or(String::new(), |full| format!(". {full}"));
                let zero = format!("From 0 to {}{full}", tick(self.unit, self.top));
                (about, format!("{zero}. Use Left and Right to hear its values"))
            }
        };
        card(p)
            .key(format!("{} card", self.key))
            .padding(CARD_PAD)
            .gap(6.0)
            .child(self.head())
            .child(row().key("drawn").w_full().child(self.ticks()).child(plot))
            .children(self.legend())
            .role("figure")
            .label(label)
            .description(description)
            .focusable(true)
            .focus_selected(s.charts.last == Some(metric))
            .ringed(p, &format!("{} card", self.key))
            .on_key(move |s: &mut AppState, ev: &KeyEvent, _: &mut Tx| read_on(s, metric, ev))
            // Only heard, as the card is only seen.
            .child(heard(spoken.unwrap_or_default()))
    }

    /// What the line covers. Just after another time span was chosen, that is still the one before.
    fn span(&self) -> Span {
        self.history.and_then(|h| Span::of(h.to - h.from)).unwrap_or(self.u.s.views.span)
    }

    /// Whether it has no more than one line, which then needs no name.
    fn single(&self) -> bool {
        self.lines.len() <= 1
    }

    fn write(&self, value: Option<f64>) -> String {
        value.map_or("—".to_string(), |v| say(self.metric, v))
    }

    fn latest(&self, name: &str) -> Option<f64> {
        match self.now.values.get(name) {
            Some(Value::Number(v)) => Some(*v),
            _ => None,
        }
    }

    fn mark(&self, key: &'static str, label: &str) -> El {
        text(label).key(key).font(type_::CAPTION).color(self.u.p.t.text_secondary)
    }

    /// What it is measured by, where it has no end of its own as a share has.
    fn fully(&self) -> Option<String> {
        let threads = || self.u.s.metrics.number(Metric::CpuThreads);
        (self.metric == Metric::SystemLoad).then(threads).flatten().map(|n| format!("Fully busy at {n}"))
    }

    /// Its name, and the value for now.
    fn head(&self) -> El {
        let p = self.u.p;
        let named = text(self.label).key("label").font(type_::STRONG).color(p.t.text);
        let named = match self.fully() {
            // Beside the name, where the value doesn't push it.
            Some(full) => {
                row().key("measured").gap(space::S2).items_center().child(named).child(self.mark("caption", &full))
            }
            None => named,
        };
        let value = match self.lines.first() {
            _ if !self.single() => None,
            Some((name, _)) => Some(self.write(self.latest(name))),
            // Without a line, several values have no place here.
            None => self.now.number().map(|v| self.write(Some(v))),
        };
        // The value changes its length with every reading, and is at its place at once. See `kit::value_box`.
        let head = row().key("head").w_full().gap(space::S3).items_center().justify_between().instant_changes();
        head.child(named)
            .children((!self.which.is_empty()).then(|| self.mark("caption", &self.which)))
            .children(value.map(|value| text(value).key("value").font(type_::VALUE).color(p.t.text)))
    }

    /// The lines, and what is heard of the time that the keyboard is at.
    fn plot(&self) -> (El, Option<String>) {
        let (u, s, p) = (self.u, self.u.s, self.u.p);
        let plot = el().key(self.key.clone()).w_full().h(HEIGHT).radius(p.corner(3.0)).clip_rounded(p.corner(3.0));
        // What marks a time is where the pointer is, and doesn't glide after it.
        let plot = if s.charts.hovered.is_some() { plot.instant_changes() } else { plot };
        if self.reading {
            let waits = el().key("reading").w_full().h(HEIGHT);
            return (plot.child(placeholder(p, waits).a11y_hidden()), None);
        }
        if let Some(why) = &self.blank {
            let words = text(&**why).font(type_::HINT).color(p.t.text_secondary).max_lines(3).align(Align::Center);
            let words = told_whole(u, words, &format!("{} blank", self.key), why, type_::HINT);
            let words = col().key("why").w_full().h(HEIGHT).px(space::S6).center().child(words);
            return (plot.fill(p.t.control_track).child(words), None);
        }
        let Some(history) = self.history else { return (plot, None) };
        let grid = [0.0, 0.5, 1.0].map(|share| {
            let line = el().key(format!("grid-{share}")).absolute(0.0, height_of(share, 1.0) - p.hair / 2.0);
            line.w_full().h(p.hair).fill(p.t.text.alpha(0.13)).a11y_hidden()
        });
        let mut shape = rune::shape::Shape::new().view_box(W, HEIGHT);
        for (i, (_, points)) in self.lines.iter().enumerate() {
            let color = if self.single() { p.accent } else { p.series(i) };
            shape = draw(shape, history, points, self.top, color, self.single());
        }
        let lines = el().key("lines").w_full().h(HEIGHT).shape(shape);
        let width = u.cx.layout_with(&self.key, |r| r[2]).unwrap_or(W).max(1.0);
        let (marks, spoken) = self.marks(history, width);
        let metric = self.metric;
        let plot = plot
            .children(grid)
            .child(lines)
            .children(marks)
            .on_pointer_move_local(move |s: &mut AppState, at: PointerEvent, _: &mut Tx| {
                s.charts.hovered = Some((metric, (at.x / width).clamp(0.0, 1.0)));
                s.charts.by_keys = false;
            })
            .on_hover_change(move |s: &mut AppState, inside, _| {
                if !inside && !s.charts.by_keys && s.charts.hovered.is_some_and(|(of, _)| of == metric) {
                    s.charts.hovered = None;
                }
            });
        (plot, spoken)
    }

    /// Marks the time that the pointer or the keyboard is at, in this chart or in another.
    fn marks(&self, history: &History, width: f32) -> (Vec<El>, Option<String>) {
        let (s, p, metric) = (self.u.s, self.u.p, self.metric);
        let (mut marks, mut spoken) = (Vec::new(), None);
        let hovered = s.charts.hovered.filter(|(of, _)| *of == metric).map(|(_, x)| x);
        if let Some(x) = hovered.filter(|_| s.overlay.is_none()) {
            let pointed = Pointed::at(history, &self.lines, x);
            if s.charts.by_keys {
                spoken = Some(pointed.said(history, &self.lines, self.label, metric));
            }
            let cross = format!("{} cross", self.key);
            marks.extend(pointed.marks(p, &cross, p.t.text_secondary, width, self.top));
            let told = pops(self.told(history, &pointed), Vec2::new(0.0, 0.5), 0.0);
            self.u.layer.borrow_mut().push(told.anchored(cross, Side::Right, Align::Center, 10.0));
        }
        if let Some(x) = pointed_beside(s, metric, history) {
            let pointed = Pointed::at(history, &self.lines, x);
            let key = format!("{} then", self.key);
            marks.extend(pointed.marks(p, &key, p.t.text_secondary.alpha(0.4), width, self.top));
            marks.extend(pointed.tag(p, metric, width, self.top));
        }
        (marks, spoken)
    }

    /// All values at one time, beside its mark.
    fn told(&self, history: &History, pointed: &Pointed) -> El {
        let p = self.u.p;
        let named = self.lines.iter().zip(&pointed.values).enumerate().map(|(i, ((name, _), value))| {
            // The name of a lone one is right above it.
            if self.single() { ("Average", p.accent, *value) } else { (*name, p.series(i), *value) }
        });
        let highest = self.single().then_some(("Highest", p.accent.alpha(0.35), pointed.highest));
        let rows = named.chain(highest).enumerate().map(|(i, (name, color, value))| {
            row()
                .key(format!("at-{i}"))
                .w_full()
                .gap(space::S2)
                .center_y()
                .child(self.dot(color))
                .child(text(name).key("name").font(type_::HINT).color(p.t.text_secondary))
                .child(el().key("space").grow(1.0).min_w(space::S2))
                .child(text(self.write(value)).key("value").font(type_::VALUE).color(p.t.text))
        });
        let none = pointed.highest.is_none() && pointed.values.iter().all(Option::is_none);
        let nothing = text("Nothing recorded").key("nothing").font(type_::HINT).color(p.t.text_secondary);
        floating(p, col().key("chart-tip"))
            .fill(p.menu)
            .min_w((ago_width(history) + 20.0).max(128.0))
            .px(10.0)
            .py(space::S2)
            .gap(space::S1)
            .a11y_hidden()
            .child(text(ago(history, pointed.time)).key("when").font(type_::STRONG).color(p.t.text))
            .children(none.then_some(nothing))
            .children(rows.filter(|_| !none))
    }

    fn dot(&self, color: Color) -> El {
        el().key("dot").size(8.0, 8.0).radius(self.u.p.corner(2.0)).fill(color)
    }

    fn axis(&self) -> El {
        let span = self.span();
        let ends = [("from", span.ago()), ("half", span.half_ago()), ("to", "Now")];
        row().key("axis").w_full().justify_between().children(ends.map(|(key, label)| self.mark(key, label)))
    }

    /// The values of the lines behind it.
    fn ticks(&self) -> El {
        let (unit, top) = (self.unit, self.top);
        let named = [("top", tick(unit, top)), ("middle", tick(unit, top / 2.0)), ("zero", "0".into())];
        let named = named.map(|(key, value)| self.mark(key, &value));
        let ticks = col().key("scale").w(SCALE).h(HEIGHT).justify_between().a11y_hidden();
        ticks.children(self.blank.is_none().then_some(named).into_iter().flatten())
    }

    /// The names of several lines with their values for now, or room for as many as there will be.
    fn legend(&self) -> Option<El> {
        // Names start below each other, in two columns where the longest fit into them.
        let charts = beside_each_other(self.u) as f32;
        let width = (self.u.page - (charts - 1.0) * space::S3) / charts;
        let columns = if (width - 2.0 * CARD_PAD - space::S3) / 2.0 >= COLUMN { 2 } else { 1 };
        let legend = col().key("legend").w_full().gap(space::S1);
        if self.reading {
            let names = self.expected();
            let line = |i| skeleton_line(self.u.p, &format!("line-{i}"), type_::HINT, 200.0);
            return (names > 0).then(|| legend.a11y_hidden().children((0..names.div_ceil(columns)).map(line)));
        }
        if self.single() {
            return None;
        }
        let mut entries: Vec<El> = (0..self.lines.len()).map(|i| self.named(i)).collect();
        if !entries.len().is_multiple_of(columns) {
            entries.push(el().key("none").w(0.0).grow(1.0));
        }
        let mut entries = entries.into_iter();
        let rows = (0..entries.len() / columns)
            .map(|i| row().key(format!("row-{i}")).w_full().gap(space::S3).children(entries.by_ref().take(columns)));
        Some(legend.children(rows.collect::<Vec<_>>()))
    }

    fn named(&self, i: usize) -> El {
        let (name, p) = (self.lines[i].0, self.u.p);
        row()
            .key(format!("line-{i}"))
            .w(0.0)
            .grow(1.0)
            .gap(6.0)
            .center_y()
            .child(self.dot(p.series(i)).a11y_hidden())
            .child(text(name).key("name").font(type_::HINT).color(p.t.text_secondary).shrink().truncate())
            .child(text(self.write(self.latest(name))).key("value").font(type_::VALUE).color(p.t.text))
    }

    /// How many names the legend will have.
    fn expected(&self) -> usize {
        if let Some(before) = self.u.s.memory.lists.get(&legend_key(self.metric)) {
            return before.rows;
        }
        match (self.now.values.len(), self.metric) {
            // What most machines have.
            (0, Metric::SensorsTemperature) => LINES,
            (0, Metric::SensorsFans) => 2,
            (0 | 1, _) => 0,
            (count, _) => count.min(LINES),
        }
    }
}

/// What the length of a chart's legend is remembered by.
fn legend_key(metric: Metric) -> String {
    format!("chart {}", metric.name())
}

/// The room of a chart's legend, in names, and what it is remembered by. None before the chart is read.
pub fn legend(s: &AppState, metric: Metric) -> Option<(String, Room)> {
    let history = s.metrics.history(metric)?.ok()?;
    let lines = drawn(s, metric, history).0.len();
    Some((legend_key(metric), Room { rows: if lines > 1 { lines } else { 0 }, height: 0.0, low: 0 }))
}

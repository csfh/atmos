//! How metrics went over time.

use rune::tok::space;
use rune::{Align, El, Key, KeyEvent, PointerEvent, Side, Tx, Vec2, col, el, row, text};

use crate::metrics::{History, Metric, State, Unit, Value};
use crate::pages;
use crate::prefs::Room;
use crate::state::{AppState, Span};
use crate::theme::{LINES, Paint, type_};
use crate::ui::kit::{
    Ringed, Ui, card, floating, grid, heard, placeholder, pops, skeleton_line, straightened, told_whole,
};

const HEIGHT: f32 = 72.0;
const W: f32 = 720.0;
/// Room for the scale beside a plot, the same for all so that their times are below each other.
const SCALE: f32 = 60.0;
const CARD_PAD: f32 = 14.0;
/// In milliseconds.
const HOUR: i64 = 60 * 60 * 1000;
/// Room in a legend for `AMD Radeon RX 6900 XT hot spot 48 °C` and its dot.
const COLUMN: f32 = 250.0;
/// How many readings Shift goes along.
const LEAP: usize = 10;
/// What marks a line where the pointer is.
const DOT: f32 = 9.0;

/// One line of a chart: what it is of, and its points as in [`History::points`].
type Line<'a> = (&'a str, &'a [[f64; 4]]);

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
    let (s, p) = (u.s, u.p);
    let now = s.metrics.get(metric);
    if now.state == State::Unavailable {
        return None;
    }
    let unit = metric.unit().unwrap_or(Unit::Count);
    let key = format!("chart {}", metric.name());
    let history = s.metrics.history(metric);
    // What the line covers. Just after another time span was chosen, that is still the one before.
    let span = history.and_then(Result::ok).and_then(|h| Span::of(h.to - h.from)).unwrap_or(s.span);
    let (lines, which) = match history {
        Some(Ok(history)) => drawn(s, metric, history),
        _ => (Vec::new(), String::new()),
    };
    let top = scale(metric, unit, &lines);
    let hovered = s.hovered.filter(|(of, _)| *of == metric).map(|(_, x)| x);
    let latest = |name: &str| match now.values.get(name) {
        Some(Value::Number(v)) => Some(*v),
        _ => None,
    };
    let write = |v: Option<f64>| v.map_or("—".to_string(), |v| say(metric, v));

    // The value changes its length with every reading, and is at its place at once. See `kit::value_box`.
    let mut head = row().key("head").w_full().gap(space::S3).items_center().justify_between().instant_changes();
    let named = text(label).key("label").font(type_::STRONG).color(p.t.text);
    let single = lines.len() <= 1;
    let mark = |key: &'static str, label: &str| text(label).key(key).font(type_::CAPTION).color(p.t.text_secondary);
    // What it is measured by: it has no end of its own as a share has.
    let full = s.metrics.threads().filter(|_| metric == Metric::SystemLoad).map(|n| format!("Fully busy at {n}"));
    head = head.child(match &full {
        // Beside the name, where the value doesn't push it.
        Some(full) => row().key("measured").gap(space::S2).items_center().child(named).child(mark("caption", full)),
        None => named,
    });
    if !which.is_empty() {
        head = head.child(mark("caption", &which));
    }
    if single {
        let value = lines.first().map_or_else(|| now.number(), |(name, _)| latest(name));
        // Without a line, several values have no place here.
        if value.is_some() || !lines.is_empty() {
            head = head.child(text(write(value)).key("value").font(type_::VALUE).color(p.t.text));
        }
    }

    // Why there is nothing to see, if so.
    let blank = match history {
        None if s.alone() => Some("Couldn't be read".into()),
        None => Some("Reading".to_string()),
        Some(Err(reason)) => Some(crate::pages::absent(reason)),
        Some(Ok(_)) if lines.is_empty() => Some("Nothing recorded yet".into()),
        Some(Ok(_)) => None,
    };
    let mut spoken = None;

    let reading = history.is_none() && !s.alone();
    let mut plot = el().key(key.clone()).w_full().h(HEIGHT).radius(p.corner(3.0)).clip_rounded(p.corner(3.0));
    // What marks a time is where the pointer is, and doesn't glide after it.
    if s.hovered.is_some() {
        plot = plot.instant_changes();
    }
    if reading {
        plot = plot.child(placeholder(p, el().key("reading").w_full().h(HEIGHT)).a11y_hidden());
    } else if blank.is_some() {
        plot = plot.fill(p.t.control_track);
    }
    if let Some(why) = blank.as_ref().filter(|_| !reading) {
        let words = text(&**why).font(type_::HINT).color(p.t.text_secondary).max_lines(3).align(Align::Center);
        let words = told_whole(u, words, &format!("{key} blank"), why, type_::HINT);
        plot = plot.child(col().key("why").w_full().h(HEIGHT).px(space::S6).center().child(words));
    }
    if let Some(Ok(history)) = history.filter(|_| blank.is_none()) {
        plot = plot.children([0.0, 0.5, 1.0].map(|share| {
            let line = el().key(format!("grid-{share}")).absolute(0.0, height_of(share, 1.0) - p.hair / 2.0);
            line.w_full().h(p.hair).fill(p.t.text.alpha(0.13)).a11y_hidden()
        }));
        let mut shape = rune::shape::Shape::new().view_box(W, HEIGHT);
        for (i, (_, points)) in lines.iter().enumerate() {
            shape = draw(shape, history, points, top, if single { p.accent } else { p.series(i) }, single);
        }
        plot = plot.child(el().key("lines").w_full().h(HEIGHT).shape(shape));
        let width = u.cx.layout_with(&key, |r| r[2]).unwrap_or(W).max(1.0);
        if let Some(x) = hovered.filter(|_| s.overlay.is_none()) {
            let pointed = Pointed::at(history, &lines, x);
            if s.by_keys {
                spoken = Some(pointed.said(history, &lines, label, metric));
            }
            let cross = format!("{key} cross");
            plot = plot.children(pointed.marks(p, &cross, p.t.text_secondary, width, top));
            let named = lines.iter().zip(&pointed.values).enumerate().map(|(i, ((name, _), value))| {
                // The name of a lone one is right above it.
                if single { ("Average", p.accent, *value) } else { (*name, p.series(i), *value) }
            });
            let highest = single.then_some(("Highest", p.accent.alpha(0.35), pointed.highest));
            let rows = named.chain(highest).enumerate().map(|(i, (name, color, value))| {
                row()
                    .key(format!("at-{i}"))
                    .w_full()
                    .gap(space::S2)
                    .center_y()
                    .child(el().key("dot").size(8.0, 8.0).radius(p.corner(2.0)).fill(color))
                    .child(text(name).key("name").font(type_::HINT).color(p.t.text_secondary))
                    .child(el().key("space").grow(1.0).min_w(space::S2))
                    .child(text(write(value)).key("value").font(type_::VALUE).color(p.t.text))
            });
            let none = pointed.highest.is_none() && pointed.values.iter().all(Option::is_none);
            let nothing =
                none.then(|| text("Nothing recorded").key("nothing").font(type_::HINT).color(p.t.text_secondary));
            let told = floating(p, col().key("chart-tip"))
                .fill(p.menu)
                .min_w((ago_width(history) + 20.0).max(128.0))
                .px(10.0)
                .py(space::S2)
                .gap(space::S1)
                .a11y_hidden()
                .child(text(ago(history, pointed.time)).key("when").font(type_::STRONG).color(p.t.text))
                .children(nothing)
                .children(rows.filter(|_| !none));
            u.layer.borrow_mut().push(pops(told, Vec2::new(0.0, 0.5), 0.0).anchored(
                cross,
                Side::Right,
                Align::Center,
                10.0,
            ));
        }
        if let Some(x) = pointed_beside(s, metric, history) {
            let pointed = Pointed::at(history, &lines, x);
            plot = plot.children(pointed.marks(p, &format!("{key} then"), p.t.text_secondary.alpha(0.4), width, top));
            plot = plot.children(pointed.tag(p, metric, width, top));
        }
        plot = plot
            .on_pointer_move_local(move |s: &mut AppState, at: PointerEvent, _: &mut Tx| {
                s.hovered = Some((metric, (at.x / width).clamp(0.0, 1.0)));
                s.by_keys = false;
            })
            .on_hover_change(move |s: &mut AppState, inside, _| {
                if !inside && !s.by_keys && s.hovered.is_some_and(|(of, _)| of == metric) {
                    s.hovered = None;
                }
            });
    }

    let axis = row()
        .key("axis")
        .w_full()
        .justify_between()
        .child(mark("from", span.ago()))
        .child(mark("half", span.half_ago()))
        .child(mark("to", "Now"));
    let mut ticks = col().key("scale").w(SCALE).h(HEIGHT).justify_between().a11y_hidden();
    if blank.is_none() {
        let named = [("top", tick(unit, top)), ("middle", tick(unit, top / 2.0)), ("zero", "0".into())];
        ticks = ticks.children(named.map(|(key, value)| mark(key, &value)));
    }
    let mut chart = card(p).key(format!("{key} card")).padding(CARD_PAD).gap(6.0).child(head).child(
        row()
            .key("drawn")
            .w_full()
            .child(ticks)
            .child(col().key("over-time").grow(1.0).min_w(0.0).gap(6.0).child(plot).child(axis)),
    );
    // Names start below each other, in two columns where the longest fit into them.
    let charts = beside_each_other(u) as f32;
    let width = (u.page - (charts - 1.0) * space::S3) / charts;
    let columns = if (width - 2.0 * CARD_PAD - space::S3) / 2.0 >= COLUMN { 2 } else { 1 };
    let legend = || col().key("legend").w_full().gap(space::S1);
    if reading {
        // The names of its lines will take this many rows.
        let before = s.prefs.lists.get(&legend_key(metric)).map(|room| room.rows);
        let names = match (now.values.len(), metric) {
            _ if before.is_some() => before.unwrap_or(0),
            // What most machines have.
            (0, Metric::SensorsTemperature) => LINES,
            (0, Metric::SensorsFans) => 2,
            (0 | 1, _) => 0,
            (count, _) => count.min(LINES),
        };
        let line = |i| skeleton_line(p, &format!("line-{i}"), type_::HINT, 200.0);
        if names > 0 {
            chart = chart.child(legend().a11y_hidden().children((0..names.div_ceil(columns)).map(line)));
        }
    }
    if !single {
        let entry = |(i, (name, _)): (usize, &Line)| {
            row()
                .key(format!("line-{i}"))
                .w(0.0)
                .grow(1.0)
                .gap(6.0)
                .center_y()
                .child(el().key("dot").size(8.0, 8.0).radius(p.corner(2.0)).fill(p.series(i)).a11y_hidden())
                .child(text(*name).key("name").font(type_::HINT).color(p.t.text_secondary).shrink().truncate())
                .child(text(write(latest(name))).key("value").font(type_::VALUE).color(p.t.text))
        };
        let mut entries: Vec<El> = lines.iter().enumerate().map(entry).collect();
        if !entries.len().is_multiple_of(columns) {
            entries.push(el().key("none").w(0.0).grow(1.0));
        }
        let mut rows = Vec::new();
        while !entries.is_empty() {
            let rest = entries.split_off(columns.min(entries.len()));
            rows.push(row().key(format!("row-{}", rows.len())).w_full().gap(space::S3).children(entries));
            entries = rest;
        }
        chart = chart.child(legend().children(rows));
    }
    let about = format!("{label}, {} until now", span.ago().to_lowercase());
    let chart = chart
        .role("figure")
        .label(match &blank {
            Some(why) => format!("{about}. {why}"),
            None => about,
        })
        .description(match &blank {
            Some(_) => String::new(),
            None => {
                let full = full.map_or(String::new(), |full| format!(". {full}"));
                format!("From 0 to {}{full}. Use Left and Right to hear its values", tick(unit, top))
            }
        })
        .focusable(true)
        .focus_selected(s.charted == Some(metric))
        .ringed(p, &format!("{key} card"))
        .on_key(move |s: &mut AppState, ev: &KeyEvent, _: &mut Tx| read_on(s, metric, ev))
        // Only heard, as the card is only seen.
        .child(heard(spoken.unwrap_or_default()));
    // As high as the one beside it.
    Some(col().key(format!("{key} place")).w_full().child(chart.grow(1.0)))
}

/// A key for the chart that has the focus: from reading to reading, ten at once with Shift as on a slider, or
/// to the first and the last.
fn read_on(s: &mut AppState, metric: Metric, ev: &KeyEvent) -> bool {
    s.charted = Some(metric);
    let shift = ev.mods.shift;
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt);
    if plain && !shift && matches!(ev.key, Key::Up | Key::Down) && s.by_keys {
        // The focus goes on by itself, and what is open goes along to the same moment.
        if let Some((next, x)) = read_along(s, metric, ev.key == Key::Down) {
            (s.hovered, s.charted) = (Some((next, x)), Some(next));
            return false;
        }
    }
    let along = matches!(ev.key, Key::Left | Key::Right);
    if !plain || !(along || !shift && matches!(ev.key, Key::Home | Key::End)) {
        // Any other key is for something else, and may take the focus along. Escape has done its
        // work with this.
        return s.close_reading() && ev.key == Key::Escape;
    }
    let now = s.hovered.filter(|(of, _)| *of == metric).map(|(_, x)| x);
    let Some(Ok(history)) = s.metrics.history(metric) else { return false };
    let Some(x) = beside(history, &drawn(s, metric, history).0, now, &ev.key, if shift { LEAP } else { 1 }) else {
        return false;
    };
    s.hovered = Some((metric, x));
    s.by_keys = true;
    true
}

/// The chart that Up or Down leads to, and where it has the moment that is read. None if it has no line there.
fn read_along(s: &AppState, metric: Metric, down: bool) -> Option<(Metric, f32)> {
    let charts = pages::charts(s.active_hub, s.span);
    let there = charts.iter().map(|c| c.metric).filter(|m| s.metrics.get(*m).state != State::Unavailable);
    let there: Vec<_> = there.collect();
    let at = there.iter().position(|m| *m == metric)?;
    // The focus stays at the first and the last.
    let next = if down { at + 1 } else { at.wrapping_sub(1) };
    let Some(&next) = there.get(next) else { return s.hovered };
    let history = s.metrics.history(next)?.ok()?;
    let read = drawn(s, next, history).0.iter().any(|(_, points)| !points.is_empty());
    Some((next, pointed_beside(s, next, history).filter(|_| read)?))
}

/// Where the reading is that a key leads to from `now`, `far` readings on. The first key leads to the latest.
fn beside(history: &History, lines: &[Line], now: Option<f32>, key: &Key, far: usize) -> Option<f32> {
    let mut times: Vec<f64> = lines.iter().flat_map(|(_, points)| points.iter().map(|q| q[0])).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let last = times.len().checked_sub(1)?;
    let at = now.map(|x| Pointed::at(history, lines, x).time);
    let i = match (key, at) {
        (Key::Home, _) => 0,
        (Key::Left, Some(at)) => times.partition_point(|t| *t < at).saturating_sub(far),
        (Key::Right, Some(at)) => (times.partition_point(|t| *t <= at) + far - 1).min(last),
        _ => last,
    };
    let (from, span) = (history.from as f64, (history.to - history.from).max(1) as f64);
    Some(((times[i] - from) / span).clamp(0.0, 1.0) as f32)
}

/// Where a chart has the time that another one is pointed at, so that they can be compared.
fn pointed_beside(s: &AppState, metric: Metric, history: &History) -> Option<f32> {
    let (of, x) = s.hovered.filter(|(of, _)| *of != metric && s.overlay.is_none())?;
    let there = s.metrics.history(of)?.ok()?;
    let time = there.from as f64 + f64::from(x) * (there.to - there.from) as f64;
    let x = (time - history.from as f64) / (history.to - history.from).max(1) as f64;
    // Those that were asked for a moment later end a moment later.
    (-0.01..=1.01).contains(&x).then_some(x.clamp(0.0, 1.0) as f32)
}

/// What a chart has at one place.
struct Pointed {
    /// How far across, from 0 to 1: on the nearest reading if there is one, so that the mark is
    /// where the line really has the value.
    x: f32,
    /// In Unix milliseconds.
    time: f64,
    /// Of each line. None where it has a gap.
    values: Vec<Option<f64>>,
    /// The highest that a lone line's value stands for.
    highest: Option<f64>,
}

impl Pointed {
    fn at(history: &History, lines: &[Line], x: f32) -> Pointed {
        let (from, span) = (history.from as f64, (history.to - history.from).max(1) as f64);
        let step = history.step_ms as f64;
        let near = |time: f64, points: &[[f64; 4]], within: f64| {
            let after = points.partition_point(|q| q[0] < time);
            let around = &points[after.saturating_sub(1)..(after + 1).min(points.len())];
            let found = around.iter().min_by(|a, b| (a[0] - time).abs().total_cmp(&(b[0] - time).abs()));
            found.filter(|q| (q[0] - time).abs() <= within).copied()
        };
        // The last line goes on for the step that its reading stands for.
        let pointer = from + f64::from(x) * span;
        let time = lines
            .iter()
            .filter_map(|(_, points)| near(pointer, points, step).map(|q| q[0]))
            .min_by(|a, b| (a - pointer).abs().total_cmp(&(b - pointer).abs()))
            .unwrap_or(pointer);
        let found: Vec<_> = lines.iter().map(|(_, points)| near(time, points, step / 2.0)).collect();
        let highest = if let [lone] = found[..] { lone.map(|q| q[3]) } else { None };
        let values = found.iter().map(|q| q.map(|q| q[1])).collect();
        Pointed { x: ((time - from) / span).clamp(0.0, 1.0) as f32, time, values, highest }
    }

    /// The color of a line. A lone one has that of the theme.
    fn color(&self, p: Paint, i: usize) -> rune::Color {
        if self.values.len() == 1 { p.accent } else { p.series(i) }
    }

    /// A line across the plot, which gets this key, and a dot on each line of the chart.
    fn marks(&self, p: Paint, key: &str, color: rune::Color, width: f32, top: f64) -> Vec<El> {
        let across = self.x * width;
        let cross = el().key(key.to_string()).absolute((across - 0.5).clamp(0.0, width - 1.0), 0.0).w(1.0).h(HEIGHT);
        let mut marks = vec![cross.fill(color).a11y_hidden()];
        for (i, value) in self.values.iter().enumerate() {
            let Some(value) = value else { continue };
            let r = DOT / 2.0;
            // Whole, also at the edges, where the plot would cut it off.
            let left = (across - r).clamp(0.0, width - DOT);
            let above = (height_of(*value, top) - r).clamp(0.0, HEIGHT - DOT);
            let dot = el().key(format!("dot-{i}")).size(DOT, DOT).absolute(left, above).radius(r);
            marks.push(dot.fill(self.color(p, i)).border(1.5, p.t.card).a11y_hidden());
        }
        marks
    }

    /// The values alone, beside the marks. The time is told where the pointer is. None in a gap.
    fn tag(&self, p: Paint, metric: Metric, width: f32, top: f64) -> Option<El> {
        const LINE: f32 = 14.0;
        const PAD: f32 = 6.0;
        /// The dot of a line, with the space beside it.
        const MARK: f32 = 6.0 + 5.0;
        let several = self.values.len() > 1;
        let values: Vec<_> =
            self.values.iter().enumerate().filter_map(|(i, v)| Some((i, (*v)?, say(metric, (*v)?)))).collect();
        let first = values.first()?.1;
        let longest =
            values.iter().map(|(.., said)| rune::text::advance(said, type_::CAPTION).ceil()).fold(0.0, f32::max);
        let (w, h) = (longest + 2.0 * PAD + if several { MARK } else { 0.0 }, LINE * values.len() as f32 + PAD);
        let away = DOT / 2.0 + 4.0;
        let across = self.x * width;
        let left = if across + away + w <= width { across + away } else { (across - away - w).max(0.0) };
        // A lone value is level with its dot.
        let middle = if several { HEIGHT / 2.0 } else { height_of(first, top) };
        let above = (middle - h / 2.0).clamp(0.0, (HEIGHT - h).max(0.0));
        let rows = values.into_iter().map(|(i, _, said)| {
            let dot = || el().key("dot").size(6.0, 6.0).radius(p.corner(2.0)).fill(self.color(p, i));
            let said = text(said).key("value").font(type_::CAPTION).color(p.t.text);
            row().key(format!("then-{i}")).h(LINE).gap(MARK - 6.0).center_y().children(several.then(dot)).child(said)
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

    /// The same in words. `label` names a line that has no name of its own.
    fn said(&self, history: &History, lines: &[Line], label: &str, metric: Metric) -> String {
        let one = |((name, _), value): (&Line, &Option<f64>)| {
            let name = if lines.len() == 1 { label } else { name };
            format!("{name} {}", value.map_or("not recorded".into(), |v| say(metric, v)))
        };
        let mut values: Vec<_> = lines.iter().zip(&self.values).map(one).collect();
        values.extend(self.highest.map(|v| format!("highest {}", say(metric, v))));
        format!("{}: {}", ago(history, self.time), values.join(", "))
    }
}

/// A value as all of the window writes it.
fn say(metric: Metric, value: f64) -> String {
    crate::pages::write(metric, &Value::Number(value))
}

/// How long before the end of a chart a time was, in the words of its axis and no closer than its readings
/// tell: `36 minutes ago`, `12 hours 35 minutes ago`, `18 days 1 hour ago`.
fn ago(history: &History, time: f64) -> String {
    let minutes = ((history.to as f64 - time) / 60_000.0).max(0.0);
    let parts = if history.step_ms < HOUR {
        let minutes = minutes.round() as u64;
        [(minutes / 60, "hour"), (minutes % 60, "minute")]
    } else {
        let hours = (minutes / 60.0).round() as u64;
        [(hours / 24, "day"), (hours % 24, "hour")]
    };
    let said: Vec<_> = parts
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n} {unit}{}", if n == 1 { "" } else { "s" }))
        .collect();
    if said.is_empty() { "Just now".into() } else { format!("{} ago", said.join(" ")) }
}

/// Room for any time of a chart, so that what tells it keeps its width on the way.
fn ago_width(history: &History) -> f32 {
    let longest = match history.to - history.from {
        _ if history.step_ms >= HOUR => "28 days 20 hours ago",
        length if length > HOUR => "20 hours 48 minutes ago",
        _ => "48 minutes ago",
    };
    rune::text::advance(longest, type_::STRONG).ceil()
}

/// How far below the top of a plot a value is drawn.
fn height_of(value: f64, top: f64) -> f32 {
    (1.0 - (value / top).clamp(0.0, 1.0) as f32) * (HEIGHT - 2.0) + 1.0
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

/// The lines that a metric's chart has, and which ones these are, if not all.
fn drawn<'a>(s: &AppState, metric: Metric, history: &'a History) -> (Vec<Line<'a>>, String) {
    let now = s.metrics.get(metric);
    highest(metric, history, |name| now.values.contains_key(name))
}

/// The lines with the highest peaks, as many as can be told apart, by name so that each keeps its
/// color; and which ones these are, if not all. Where there are too many, what isn't measured any more, such
/// as a sensor that was unplugged or has another name now, makes room for what is.
fn highest(metric: Metric, history: &History, measured: impl Fn(&str) -> bool) -> (Vec<Line<'_>>, String) {
    let peak = |points: &[[f64; 4]]| points.iter().map(|q| q[3]).fold(f64::MIN, f64::max);
    let mut lines: Vec<Line> = history
        .points
        .iter()
        .filter(|(_, points)| !points.is_empty())
        .map(|(name, points)| (name.as_str(), &points[..]))
        .collect();
    // A mainboard has more connectors than fans.
    if metric == Metric::SensorsFans && lines.iter().any(|line| peak(line.1) > 0.0) {
        lines.retain(|line| peak(line.1) > 0.0);
    }
    if lines.len() > LINES && lines.iter().any(|(name, _)| measured(name)) {
        lines.retain(|(name, _)| measured(name));
    }
    let all = lines.len();
    lines.sort_by(|a, b| peak(b.1).total_cmp(&peak(a.1)));
    let mut which = if all > LINES { format!("The {LINES} highest of {all}") } else { String::new() };
    if all > LINES && metric == Metric::SensorsTemperature {
        // Those of one device go up and down together.
        let names: Vec<&str> = lines.iter().map(|(name, _)| *name).collect();
        let mut told = Vec::new();
        lines.retain(|(name, _)| {
            let device = device(name, &names);
            let first = !told.contains(&device);
            told.push(device);
            first
        });
        which = match lines.len() {
            devices if devices > LINES => format!("The {LINES} hottest of {devices} devices"),
            _ => "The hottest sensor of each device".into(),
        };
    }
    lines.truncate(LINES);
    lines.sort_by_key(|(name, _)| *name);
    (lines, which)
}

/// The device that a sensor is of: `AMD Radeon RX 6900 XT hot spot` is of the one that has the rest of its
/// name. Those of a mainboard all say what they are near.
fn device<'a>(sensor: &'a str, all: &[&'a str]) -> &'a str {
    let of = |device: &str| sensor.strip_prefix(device).is_some_and(|rest| rest.starts_with(' '));
    let named = all.iter().copied().filter(|device| of(device)).min_by_key(|device| device.len());
    named.unwrap_or(if of("Mainboard") { "Mainboard" } else { sensor })
}

/// A value on the scale, which has no digits that say nothing: `20 W`, not `20.0 W`.
fn tick(unit: Unit, value: f64) -> String {
    let said = unit.format(value);
    let end = said.find(|c: char| !(c.is_ascii_digit() || ".,".contains(c))).unwrap_or(said.len());
    let (number, name) = said.split_at(end);
    match number.contains('.') {
        true => format!("{}{name}", number.trim_end_matches('0').trim_end_matches('.')),
        false => said,
    }
}

/// The next round number, in the unit that it is written in.
fn round_up(unit: Unit, value: f64) -> f64 {
    let thousand = match unit {
        Unit::Bytes => 1024.0,
        Unit::BytesPerSecond | Unit::Hertz | Unit::BitsPerSecond => 1000.0,
        _ => f64::INFINITY,
    };
    let mut one = 1.0;
    while thousand.is_finite() && value / one > 1000.0 {
        one *= thousand;
    }
    let ten = 10f64.powf((value / one).log10().floor());
    // Half of it is on the scale, too.
    let fine: &[f64] = if ten >= 10.0 { &[1.2, 1.6] } else { &[] };
    let mut steps = [&[1.0], fine, &[2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0]].concat().into_iter().map(|n| match n * ten {
        // A thousand of one unit is written as one of the next, so it has to be that.
        n if thousand.is_finite() && n > 999.0 => thousand * one,
        n => n * one,
    });
    steps.find(|step| *step >= value * 0.999).unwrap_or(value)
}

/// The value at the top of a chart. Shares go to 100, so that half full looks half full.
fn scale(metric: Metric, unit: Unit, lines: &[Line]) -> f64 {
    if unit == Unit::Percent {
        return 100.0;
    }
    let peak = lines.iter().flat_map(|(_, points)| points.iter()).map(|q| q[3]).fold(0.0, f64::max);
    // A line of noise isn't news: below these an idle machine draws low.
    let floor = match unit {
        Unit::BytesPerSecond => 1e6,
        Unit::Celsius => 60.0,
        Unit::Rpm => 1000.0,
        Unit::Watts => 20.0,
        _ if metric == Metric::SystemLoad => 1.0,
        _ => 1.0,
    };
    round_up(unit, (peak * 1.05).max(floor))
}

/// The average as a line. A lone one also has the highest as a faint fill. The time axis is what
/// was asked for, so a time without readings stays empty.
fn draw(
    mut shape: rune::shape::Shape,
    history: &History,
    points: &[[f64; 4]],
    top: f64,
    color: rune::Color,
    filled: bool,
) -> rune::shape::Shape {
    let span = (history.to - history.from).max(1) as f64;
    let step = history.step_ms as f64;
    let x = |at: f64| ((at - history.from as f64) / span).clamp(0.0, 1.0) as f32 * W;
    let y = |v: f64| height_of(v, top);
    for run in points.chunk_by(|a, b| b[0] - a[0] <= step * 1.5) {
        let last = run[run.len() - 1];
        // Each point stands for the step that begins there.
        let line = |of: fn(&[f64; 4]) -> f64| {
            let mut line: Vec<[f32; 2]> = run.iter().map(|q| [x(q[0]), y(of(q))]).collect();
            line.push([x(last[0] + step), y(of(&last))]);
            straightened(&line)
        };
        if filled {
            for strip in strips(&line(|q| q[3])) {
                shape = shape.fill(strip, color.alpha(0.14));
            }
        }
        shape = shape.stroke(line(|q| q[1]), if filled { 1.5 } else { 2.0 }, color);
    }
    shape
}

/// The area below a line, in strips beside each other. Rune cuts an area into triangles again in every
/// frame in which anything in the window moves, and that time grows much faster than the points do.
fn strips(line: &[[f32; 2]]) -> impl Iterator<Item = Vec<[f32; 2]>> {
    const SEGMENTS: usize = 8;
    (0..line.len().saturating_sub(1)).step_by(SEGMENTS).map(|from| {
        // The last point of one is the first of the next.
        let mut strip = line[from..(from + SEGMENTS + 1).min(line.len())].to_vec();
        strip.extend([[strip[strip.len() - 1][0], HEIGHT], [strip[0][0], HEIGHT]]);
        strip
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They meet without a gap, and none has more than a few points.
    #[test]
    fn the_strips_make_up_the_whole_area() {
        for points in [2, 8, 9, 10, 17, 288] {
            let line: Vec<[f32; 2]> = (0..points).map(|i| [i as f32, (i % 7) as f32]).collect();
            let strips: Vec<_> = strips(&line).collect();
            let tops: Vec<_> = strips.iter().map(|strip| &strip[..strip.len() - 2]).collect();
            assert!(tops.iter().all(|top| (2..=9).contains(&top.len())), "{points}");
            assert!(tops.windows(2).all(|two| two[0].last() == two[1].first()), "{points}");
            let again: Vec<_> = tops.iter().flat_map(|top| &top[1..]).copied().collect();
            assert_eq!((tops[0][0], &again[..]), (line[0], &line[1..]));
            for (strip, top) in strips.iter().zip(&tops) {
                assert_eq!(strip[top.len()..], [[top[top.len() - 1][0], HEIGHT], [top[0][0], HEIGHT]]);
            }
        }
        assert_eq!(strips(&[[0.0, 0.0]]).count(), 0);
    }

    #[test]
    fn a_time_is_told_as_closely_as_the_readings_are() {
        const MINUTE: i64 = 60 * 1000;
        let to = 1_800_000_000_000;
        for (span, before, want) in [
            (Span::Hour, 0, "Just now"),
            (Span::Hour, 20 * 1000, "Just now"),
            (Span::Hour, 36 * MINUTE + 17_000, "36 minutes ago"),
            (Span::Hour, HOUR, "1 hour ago"),
            (Span::Day, 5 * MINUTE, "5 minutes ago"),
            (Span::Day, 61 * MINUTE, "1 hour 1 minute ago"),
            (Span::Day, 12 * HOUR + 35 * MINUTE, "12 hours 35 minutes ago"),
            // As the axis says it.
            (Span::Day, 24 * HOUR, "24 hours ago"),
            (Span::Month, 15 * HOUR + 20 * MINUTE, "15 hours ago"),
            (Span::Month, 18 * 24 * HOUR + HOUR, "18 days 1 hour ago"),
            (Span::Month, 30 * 24 * HOUR, "30 days ago"),
        ] {
            let (length, steps) = span.steps();
            let history = History { from: to - length, to, step_ms: length / i64::from(steps), ..History::default() };
            assert_eq!(ago(&history, (to - before) as f64), want);
            // Any other time takes no more room.
            for minute in 0..length / MINUTE {
                let said = ago(&history, (to - minute * MINUTE) as f64);
                let width = rune::text::advance(&said, type_::STRONG);
                assert!(width <= ago_width(&history).max(108.0) + 0.5, "{said}: {width}");
            }
        }
    }

    #[test]
    fn the_pointer_is_on_the_nearest_reading() {
        let q = |t: f64, v: f64| [t, v, v, v];
        let history = History { from: 0, to: 1000, step_ms: 100, points: Default::default() };
        let (a, b) = ([q(0.0, 1.0), q(100.0, 2.0), q(900.0, 3.0)], [q(100.0, 7.0)]);
        let lines: [Line; 2] = [("a", &a), ("b", &b)];
        let at = |x| {
            let p = Pointed::at(&history, &lines, x);
            ((p.x * 1000.0).round(), p.time.round(), p.values)
        };
        assert_eq!(at(0.0), (0.0, 0.0, vec![Some(1.0), None]));
        assert_eq!(at(0.08), (100.0, 100.0, vec![Some(2.0), Some(7.0)]));
        // In a gap there is only the time, and that is where the pointer is.
        assert_eq!(at(0.5), (500.0, 500.0, vec![None, None]));
        assert_eq!(at(1.0), (900.0, 900.0, vec![Some(3.0), None]));
    }

    #[test]
    fn a_chart_shows_the_highest_lines_and_all_of_a_share() {
        let points = |v: f64| vec![[0.0, v, v, v]];
        let names = ["a", "b", "c", "d", "e", "f"];
        let history = History {
            points: names.iter().enumerate().map(|(i, n)| (n.to_string(), points(i as f64 * 20.0))).collect(),
            ..History::default()
        };
        let (lines, which) = highest(Metric::GpuUsage, &history, |_| true);
        assert_eq!(lines.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["c", "d", "e", "f"]);
        assert_eq!(which, "The 4 highest of 6");
        assert_eq!(scale(Metric::CpuUsage, Unit::Percent, &lines), 100.0);
        assert_eq!(scale(Metric::SensorsTemperature, Unit::Celsius, &lines), 120.0);
        assert_eq!(scale(Metric::SensorsTemperature, Unit::Celsius, &[]), 60.0);
    }

    #[test]
    fn what_is_measured_goes_before_what_was() {
        let line = |name: &str, peak: f64| (name.to_string(), vec![[0.0, peak, peak, peak]]);
        let history = |points| History { from: 0, to: 1000, step_ms: 1000, points };
        let names = |history: &History, now: &[&str]| {
            let (lines, which) = highest(Metric::GpuUsage, history, |name| now.contains(&name));
            (lines.iter().map(|(name, _)| name.to_string()).collect::<Vec<_>>().join(" "), which)
        };
        let many =
            history([("a", 9.0), ("b", 8.0), ("c", 1.0), ("d", 2.0), ("e", 3.0)].map(|(n, v)| line(n, v)).into());
        assert_eq!(names(&many, &["a", "b", "c", "d", "e"]), ("a b d e".into(), "The 4 highest of 5".into()));
        assert_eq!(names(&many, &["c", "d", "e"]), ("c d e".into(), String::new()));
        // Nothing was read yet.
        assert_eq!(names(&many, &[]), ("a b d e".into(), "The 4 highest of 5".into()));
        // There is room for the one that is gone.
        let few = history([("a", 9.0), ("c", 1.0)].map(|(n, v)| line(n, v)).into());
        assert_eq!(names(&few, &["c"]), ("a c".into(), String::new()));
    }

    #[test]
    fn sensors_that_say_little_make_room() {
        let shown = |metric, all: &[(&str, f64)]| {
            let points = all.iter().map(|(name, v)| (name.to_string(), vec![[0.0, *v, *v, *v]])).collect();
            let history = History { points, ..History::default() };
            let (lines, which) = highest(metric, &history, |_| true);
            (lines.iter().map(|(name, _)| name.to_string()).collect::<Vec<_>>(), which)
        };
        // Connectors without a fan, but not all the fans of a machine that is at rest.
        let fans = shown(Metric::SensorsFans, &[("Mainboard 1", 900.0), ("Mainboard 2", 0.0), ("RX 6900", 1200.0)]);
        assert_eq!(fans, (vec!["Mainboard 1".into(), "RX 6900".into()], String::new()));
        assert_eq!(shown(Metric::SensorsFans, &[("1", 0.0), ("2", 0.0)]).0.len(), 2);

        let mut all = vec![
            ("AMD Radeon Graphics", 40.0),
            ("AMD Radeon RX 6900 XT", 61.0),
            ("AMD Radeon RX 6900 XT hot spot", 95.0),
            ("AMD Radeon RX 6900 XT memory", 66.0),
            ("Mainboard near processor", 88.0),
            ("Mainboard processor estimate", 90.0),
            ("Processor", 89.0),
        ];
        let hottest =
            ["AMD Radeon Graphics", "AMD Radeon RX 6900 XT hot spot", "Mainboard processor estimate", "Processor"];
        let (names, which) = shown(Metric::SensorsTemperature, &all);
        assert_eq!((names, which.as_str()), (hottest.map(String::from).to_vec(), "The hottest sensor of each device"));
        all.push(("Wi-Fi", 50.0));
        let (names, which) = shown(Metric::SensorsTemperature, &all);
        assert!(names.contains(&"Wi-Fi".into()) && names.len() == LINES, "{names:?}");
        assert_eq!(which, "The 4 hottest of 5 devices");
        // All of a few are shown.
        assert_eq!(shown(Metric::SensorsTemperature, &all[1..5]).0.len(), 4);
    }

    /// The top of a scale and the middle of it.
    #[test]
    fn a_scale_has_round_numbers() {
        let said = |unit, value| {
            let top = round_up(unit, value);
            assert!(top >= value * 0.999 && top <= value * 2.0, "{value} up to {top}");
            [tick(unit, top), tick(unit, top / 2.0)]
        };
        const MB: f64 = 1e6;
        assert_eq!(said(Unit::Percent, 100.0), ["100%", "50%"]);
        assert_eq!(said(Unit::Celsius, 60.0), ["60 °C", "30 °C"]);
        assert_eq!(said(Unit::Celsius, 97.0), ["100 °C", "50 °C"]);
        assert_eq!(said(Unit::Factor, 1.0), ["1", "0.5"]);
        assert_eq!(said(Unit::Factor, 46.2), ["50", "25"]);
        assert_eq!(said(Unit::Watts, 20.0), ["20 W", "10 W"]);
        assert_eq!(said(Unit::Rpm, 4300.0), ["5000 RPM", "2500 RPM"]);
        assert_eq!(said(Unit::BytesPerSecond, MB), ["1 MB/s", "500 KB/s"]);
        assert_eq!(said(Unit::BytesPerSecond, 2.3 * MB), ["3 MB/s", "1.5 MB/s"]);
        assert_eq!(said(Unit::BytesPerSecond, 1010.0 * MB), ["2 GB/s", "1 GB/s"]);
        assert_eq!(said(Unit::BytesPerSecond, 924.0 * MB), ["1 GB/s", "500 MB/s"]);
        for i in 1..4000 {
            let value = f64::from(i * i) * 999.0;
            let [top, _] = said(Unit::BytesPerSecond, value);
            // What is written there is the number that it is at.
            let (number, unit) = top.split_once(' ').unwrap();
            let one = [("KB/s", 1e3), ("MB/s", MB), ("GB/s", 1e3 * MB)].iter().find(|(u, _)| *u == unit).unwrap().1;
            let written = number.parse::<f64>().unwrap() * one;
            assert!((written / round_up(Unit::BytesPerSecond, value) - 1.0).abs() < 1e-9, "{top} for {value}");
        }
    }
}

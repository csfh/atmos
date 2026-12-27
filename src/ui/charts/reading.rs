//! Reading a chart at one place, with the pointer or the keyboard.

use rune::{El, Key, KeyEvent, col, el, row, text};

use super::HEIGHT;
use super::lines::{Line, drawn};
use super::scale::height_of;
use crate::metrics::{History, Metric, State, Value};
use crate::pages;
use crate::state::AppState;
use crate::theme::{Paint, type_};

/// In milliseconds.
pub(super) const HOUR: i64 = 60 * 60 * 1000;

/// How many readings Shift goes along.
const LEAP: usize = 10;

/// What marks a line where the pointer is.
const DOT: f32 = 9.0;

/// A key for the chart that has the focus: from reading to reading, ten at once with Shift as on a slider, or
/// to the first and the last.
pub(super) fn read_on(s: &mut AppState, metric: Metric, ev: &KeyEvent) -> bool {
    s.charts.last = Some(metric);
    let shift = ev.mods.shift;
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt);
    if plain && !shift && matches!(ev.key, Key::Up | Key::Down) && s.charts.by_keys {
        // The focus goes on by itself, and what is open goes along to the same moment.
        if let Some((next, x)) = read_along(s, metric, ev.key == Key::Down) {
            (s.charts.hovered, s.charts.last) = (Some((next, x)), Some(next));
            return false;
        }
    }
    let along = matches!(ev.key, Key::Left | Key::Right);
    if !plain || !(along || !shift && matches!(ev.key, Key::Home | Key::End)) {
        // Any other key is for something else, and may take the focus along. Escape has done its
        // work with this.
        return s.close_reading() && ev.key == Key::Escape;
    }
    let now = s.charts.hovered.filter(|(of, _)| *of == metric).map(|(_, x)| x);
    let Some(Ok(history)) = s.metrics.history(metric) else { return false };
    let Some(x) = beside(history, &drawn(s, metric, history).0, now, &ev.key, if shift { LEAP } else { 1 }) else {
        return false;
    };
    s.charts.hovered = Some((metric, x));
    s.charts.by_keys = true;
    true
}

/// The chart that Up or Down leads to, and where it has the moment that is read. None if it has no line there.
fn read_along(s: &AppState, metric: Metric, down: bool) -> Option<(Metric, f32)> {
    let charts = pages::charts(s.active_hub, s.views.span);
    let there = charts.iter().map(|c| c.metric).filter(|m| s.metrics.get(*m).state != State::Unavailable);
    let there: Vec<_> = there.collect();
    let at = there.iter().position(|m| *m == metric)?;
    // The focus stays at the first and the last.
    let next = if down { at + 1 } else { at.wrapping_sub(1) };
    let Some(&next) = there.get(next) else { return s.charts.hovered };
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
pub(super) fn pointed_beside(s: &AppState, metric: Metric, history: &History) -> Option<f32> {
    let (of, x) = s.charts.hovered.filter(|(of, _)| *of != metric && s.overlay.is_none())?;
    let there = s.metrics.history(of)?.ok()?;
    let time = there.from as f64 + f64::from(x) * (there.to - there.from) as f64;
    let x = (time - history.from as f64) / (history.to - history.from).max(1) as f64;
    // Those that were asked for a moment later end a moment later.
    (-0.01..=1.01).contains(&x).then_some(x.clamp(0.0, 1.0) as f32)
}

/// What a chart has at one place.
pub(super) struct Pointed {
    /// How far across, from 0 to 1: on the nearest reading if there is one, so that the mark is
    /// where the line really has the value.
    pub(super) x: f32,
    /// In Unix milliseconds.
    pub(super) time: f64,
    /// Of each line. None where it has a gap.
    pub(super) values: Vec<Option<f64>>,
    /// The highest that a lone line's value stands for.
    pub(super) highest: Option<f64>,
}

impl Pointed {
    pub(super) fn at(history: &History, lines: &[Line], x: f32) -> Pointed {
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
    pub(super) fn color(&self, p: Paint, i: usize) -> rune::Color {
        if self.values.len() == 1 { p.accent } else { p.series(i) }
    }

    /// A line across the plot, which gets this key, and a dot on each line of the chart.
    pub(super) fn marks(&self, p: Paint, key: &str, color: rune::Color, width: f32, top: f64) -> Vec<El> {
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
    pub(super) fn tag(&self, p: Paint, metric: Metric, width: f32, top: f64) -> Option<El> {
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
    pub(super) fn said(&self, history: &History, lines: &[Line], label: &str, metric: Metric) -> String {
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
pub(super) fn say(metric: Metric, value: f64) -> String {
    crate::pages::write(metric, &Value::Number(value))
}

/// How long before the end of a chart a time was, in the words of its axis and no closer than its readings
/// tell: `36 minutes ago`, `12 hours 35 minutes ago`, `18 days 1 hour ago`.
pub(super) fn ago(history: &History, time: f64) -> String {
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
pub(super) fn ago_width(history: &History) -> f32 {
    let longest = match history.to - history.from {
        _ if history.step_ms >= HOUR => "28 days 20 hours ago",
        length if length > HOUR => "20 hours 48 minutes ago",
        _ => "48 minutes ago",
    };
    rune::text::advance(longest, type_::STRONG).ceil()
}

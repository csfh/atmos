//! How metrics went over time.

mod lines;
mod plot;
mod reading;
mod scale;
#[cfg(test)]
mod tests;

use rune::tok::space;
use rune::{Align, El, KeyEvent, PointerEvent, Side, Tx, Vec2, col, el, row, text};

use crate::memory::Room;
use crate::metrics::{Metric, State, Unit, Value};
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
    let (s, p) = (u.s, u.p);
    let now = s.metrics.get(metric);
    if now.state == State::Unavailable {
        return None;
    }
    let unit = metric.unit().unwrap_or(Unit::Count);
    let key = format!("chart {}", metric.name());
    let history = s.metrics.history(metric);
    // What the line covers. Just after another time span was chosen, that is still the one before.
    let span = history.and_then(Result::ok).and_then(|h| Span::of(h.to - h.from)).unwrap_or(s.views.span);
    let (lines, which) = match history {
        Some(Ok(history)) => drawn(s, metric, history),
        _ => (Vec::new(), String::new()),
    };
    let top = scale(metric, unit, &lines);
    let hovered = s.charts.hovered.filter(|(of, _)| *of == metric).map(|(_, x)| x);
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
    if s.charts.hovered.is_some() {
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
            if s.charts.by_keys {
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
                s.charts.hovered = Some((metric, (at.x / width).clamp(0.0, 1.0)));
                s.charts.by_keys = false;
            })
            .on_hover_change(move |s: &mut AppState, inside, _| {
                if !inside && !s.charts.by_keys && s.charts.hovered.is_some_and(|(of, _)| of == metric) {
                    s.charts.hovered = None;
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
        let before = s.memory.lists.get(&legend_key(metric)).map(|room| room.rows);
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
        .focus_selected(s.charts.last == Some(metric))
        .ringed(p, &format!("{key} card"))
        .on_key(move |s: &mut AppState, ev: &KeyEvent, _: &mut Tx| read_on(s, metric, ev))
        // Only heard, as the card is only seen.
        .child(heard(spoken.unwrap_or_default()));
    // As high as the one beside it.
    Some(col().key(format!("{key} place")).w_full().child(chart.grow(1.0)))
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

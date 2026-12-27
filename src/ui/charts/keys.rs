//! Reading a chart with the keyboard.

use atmos_protocol::view::{Kind, Plot};
use rune::{Key, KeyEvent};

use super::marks::pointed_beside;
use super::pointed::{Pointed, across};
use crate::state::AppState;

/// How many readings Shift goes along.
const LEAP: usize = 10;

/// A key for the chart that has the focus: from reading to reading, ten at once with Shift as on a slider, or
/// to the first and the last.
pub(super) fn read_on(s: &mut AppState, metric: &str, ev: &KeyEvent) -> bool {
    s.charts.last = Some(metric.into());
    let shift = ev.mods.shift;
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt);
    if plain && !shift && matches!(ev.key, Key::Up | Key::Down) && s.charts.by_keys {
        // The focus goes on by itself, and what is open goes along to the same moment.
        if let Some((next, x)) = read_along(s, metric, ev.key == Key::Down) {
            (s.charts.hovered, s.charts.last) = (Some((next.clone(), x)), Some(next));
            return false;
        }
    }
    let along = matches!(ev.key, Key::Left | Key::Right);
    if !plain || !(along || !shift && matches!(ev.key, Key::Home | Key::End)) {
        // Any other key is for something else, and may take the focus along. Escape has done its
        // work with this.
        return s.close_reading() && ev.key == Key::Escape;
    }
    let now = s.charts.hovered.as_ref().filter(|(of, _)| of == metric).map(|(_, x)| *x);
    let plot = s.feed.chart(metric);
    let Some(x) = plot.and_then(|plot| beside(plot, now, &ev.key, if shift { LEAP } else { 1 })) else { return false };
    s.charts.hovered = Some((metric.into(), x));
    s.charts.by_keys = true;
    true
}

/// The chart that Up or Down leads to, and where it has the moment that is read. None if it has no line there.
fn read_along(s: &AppState, metric: &str, down: bool) -> Option<(String, f32)> {
    let charts = s.feed.page()?.items().filter(|item| item.kind == Kind::Chart);
    let there: Vec<_> = charts.map(|item| &*item.metric).collect();
    let at = there.iter().position(|of| *of == metric)?;
    // The focus stays at the first and the last.
    let next = if down { at + 1 } else { at.wrapping_sub(1) };
    let Some(&next) = there.get(next) else { return s.charts.hovered.clone() };
    let plot = s.feed.chart(next).filter(|plot| !plot.lines.is_empty())?;
    Some((next.into(), pointed_beside(s, next, plot)?))
}

/// Where the reading is that a key leads to from `now`, `far` readings on. The first key leads to the latest.
fn beside(plot: &Plot, now: Option<f32>, key: &Key, far: usize) -> Option<f32> {
    let mut times: Vec<_> = plot.lines.iter().flat_map(|line| line.points.iter().map(|point| point.at)).collect();
    times.sort_unstable();
    times.dedup();
    let last = times.len().checked_sub(1)?;
    let at = now.map(|x| Pointed::at(plot, x).time);
    let i = match (key, at) {
        (Key::Home, _) => 0,
        (Key::Left, Some(at)) => times.partition_point(|time| *time < at).saturating_sub(far),
        (Key::Right, Some(at)) => (times.partition_point(|time| *time <= at) + far - 1).min(last),
        _ => last,
    };
    Some(across(plot, times[i]).clamp(0.0, 1.0) as f32)
}

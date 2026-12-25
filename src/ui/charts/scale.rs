//! The scale beside a chart.

use super::HEIGHT;
use super::lines::Line;
use crate::metrics::{Metric, Unit};

/// How far below the top of a plot a value is drawn.
pub(super) fn height_of(value: f64, top: f64) -> f32 {
    (1.0 - (value / top).clamp(0.0, 1.0) as f32) * (HEIGHT - 2.0) + 1.0
}

/// A value on the scale, which has no digits that say nothing: `20 W`, not `20.0 W`.
pub(super) fn tick(unit: Unit, value: f64) -> String {
    let said = unit.format(value);
    let end = said.find(|c: char| !(c.is_ascii_digit() || ".,".contains(c))).unwrap_or(said.len());
    let (number, name) = said.split_at(end);
    match number.contains('.') {
        true => format!("{}{name}", number.trim_end_matches('0').trim_end_matches('.')),
        false => said,
    }
}

/// The next round number, in the unit that it is written in.
pub(super) fn round_up(unit: Unit, value: f64) -> f64 {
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
pub(super) fn scale(metric: Metric, unit: Unit, lines: &[Line]) -> f64 {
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

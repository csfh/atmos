//! Which lines a chart has.

use crate::metrics::{History, Metric};
use crate::state::AppState;
use crate::theme::LINES;

/// One line of a chart: what it is of, and its points as in [`History::points`].
pub(super) type Line<'a> = (&'a str, &'a [[f64; 4]]);

/// The lines that a metric's chart has, and which ones these are, if not all.
pub(super) fn drawn<'a>(s: &AppState, metric: Metric, history: &'a History) -> (Vec<Line<'a>>, String) {
    let now = s.metrics.get(metric);
    highest(metric, history, |name| now.values.contains_key(name))
}

/// The lines with the highest peaks, as many as can be told apart, by name so that each keeps its
/// color; and which ones these are, if not all. Where there are too many, what isn't measured any more, such
/// as a sensor that was unplugged or has another name now, makes room for what is.
pub(super) fn highest(metric: Metric, history: &History, measured: impl Fn(&str) -> bool) -> (Vec<Line<'_>>, String) {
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

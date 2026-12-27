//! What a chart has at one place.

use atmos_protocol::view::{Plot, Sample};

use super::ago::ago;

pub(super) struct Pointed<'a> {
    /// How far across, from 0 to 1: on the nearest reading if there is one, so that the mark is
    /// where the line really has the value.
    pub(super) x: f32,
    /// In Unix milliseconds.
    pub(super) time: i64,
    /// Of each line. None where it has a gap.
    pub(super) values: Vec<Option<&'a Sample>>,
}

/// How far across a plot a time is.
pub(super) fn across(plot: &Plot, time: i64) -> f64 {
    (time - plot.from) as f64 / (plot.to - plot.from).max(1) as f64
}

/// The reading that is nearest to a time, if one is this near.
fn near(points: &[Sample], time: i64, within: i64) -> Option<&Sample> {
    let after = points.partition_point(|point| point.at < time);
    let around = &points[after.saturating_sub(1)..(after + 1).min(points.len())];
    around.iter().min_by_key(|point| (point.at - time).abs()).filter(|point| (point.at - time).abs() <= within)
}

impl<'a> Pointed<'a> {
    pub(super) fn at(plot: &'a Plot, x: f32) -> Pointed<'a> {
        // The last line goes on for the step that its reading stands for.
        let pointer = plot.from + (f64::from(x) * (plot.to - plot.from).max(1) as f64).round() as i64;
        let nearest = plot.lines.iter().filter_map(|line| near(&line.points, pointer, plot.step));
        let time = nearest.map(|point| point.at).min_by_key(|at| (at - pointer).abs()).unwrap_or(pointer);
        let values = plot.lines.iter().map(|line| near(&line.points, time, plot.step / 2)).collect();
        Pointed { x: across(plot, time).clamp(0.0, 1.0) as f32, time, values }
    }

    /// The highest that a lone line's value stands for.
    pub(super) fn peak(&self) -> Option<&'a str> {
        let [Some(lone)] = self.values[..] else { return None };
        Some(&*lone.peak).filter(|peak| !peak.is_empty())
    }

    /// The same in words. `label` names a line that has no name of its own.
    pub(super) fn said(&self, plot: &Plot, label: &str) -> String {
        let named = plot.lines.iter().map(|line| if plot.lines.len() == 1 { label } else { &line.name });
        let says = |value: &Option<&Sample>| value.map_or("not recorded".to_string(), |point| point.says.clone());
        let mut values: Vec<_> =
            named.zip(&self.values).map(|(name, value)| format!("{name} {}", says(value))).collect();
        values.extend(self.peak().map(|peak| format!("highest {peak}")));
        format!("{}: {}", ago(plot, self.time), values.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use atmos_protocol::view::Line;

    use super::*;

    #[test]
    fn the_pointer_is_on_the_nearest_reading() {
        let line = |points: &[(i64, f64)]| Line {
            points: points.iter().map(|&(at, average)| Sample { at, average, ..Sample::default() }).collect(),
            ..Line::default()
        };
        let lines = vec![line(&[(0, 1.0), (100, 2.0), (900, 3.0)]), line(&[(100, 7.0)])];
        let plot = Plot { from: 0, to: 1000, step: 100, lines, ..Plot::default() };
        let at = |x| {
            let there = Pointed::at(&plot, x);
            let values: Vec<_> = there.values.iter().map(|value| value.map(|point| point.average)).collect();
            ((there.x * 1000.0).round(), there.time, values)
        };
        assert_eq!(at(0.0), (0.0, 0, vec![Some(1.0), None]));
        assert_eq!(at(0.08), (100.0, 100, vec![Some(2.0), Some(7.0)]));
        // In a gap there is only the time, and that is where the pointer is.
        assert_eq!(at(0.5), (500.0, 500, vec![None, None]));
        assert_eq!(at(1.0), (900.0, 900, vec![Some(3.0), None]));
    }
}

//! Where the values of a slider are along it.

#[cfg(test)]
mod tests;
mod typed;

pub use typed::{range, read, reminder, typed};

use crate::metrics::{Metric, Unit};

/// Times to choose from, in seconds, each as far along as the next. Evenly spread over hours, the
/// few minutes that most want would be next to nothing.
const TIMES: [f64; 17] = [
    0.0, 30.0, 60.0, 90.0, 120.0, 150.0, 180.0, 240.0, 300.0, 600.0, 900.0, 1200.0, 1800.0, 2700.0, 3600.0, 5400.0,
    7200.0,
];

/// See [`Scale::usual`]. Those of the kernel are Linux's own, and of the files that can be watched Arch's.
pub const USUAL: [(Metric, f64); 6] = [
    (Metric::InputSensitivity, 0.0),
    (Metric::TweaksSwappiness, 60.0),
    (Metric::TweaksCachePressure, 100.0),
    (Metric::TweaksDirtyBackground, 10.0),
    (Metric::TweaksDirtyRatio, 20.0),
    (Metric::TweaksFileWatches, 524_288.0),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// What it is unless somebody changes it, where the page says that. The slider shows where it is.
    pub usual: Option<f64>,
    /// The only values to choose from, spread evenly, for what isn't even itself.
    stops: Vec<f64>,
}

impl Scale {
    pub fn of(metric: Metric) -> Scale {
        let (min, max, step) = metric.range().unwrap_or((0.0, 1.0, 1.0));
        let usual = USUAL.iter().find(|(of, _)| *of == metric).map(|(_, usual)| *usual);
        Scale { usual, ..Scale::new(min, max, step, metric.unit() == Some(Unit::Seconds) && max >= 3600.0) }
    }

    /// That of a control of a device: its lowest and highest value, and the step between two.
    pub fn even((min, max, step): (f64, f64, f64)) -> Scale {
        Scale::new(min, max, step, false)
    }

    fn new(min: f64, max: f64, step: f64, times: bool) -> Scale {
        let fits = |v: &f64| (min..=max).contains(v) && (v - min) % step == 0.0;
        let stops = if times { TIMES.into_iter().filter(fits).collect() } else { Vec::new() };
        Scale { min, max, step, usual: None, stops }
    }

    /// How far along a value is, from 0 to 1. One that isn't a stop is between two.
    pub fn place(&self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max);
        let Some(next) = self.stops.iter().position(|&stop| stop >= v) else {
            return (v - self.min) / (self.max - self.min);
        };
        let Some(last) = next.checked_sub(1) else { return 0.0 };
        let part = (v - self.stops[last]) / (self.stops[next] - self.stops[last]);
        (last as f64 + part) / (self.stops.len() - 1) as f64
    }

    /// The value to choose that is nearest to there.
    pub fn at(&self, place: f64) -> f64 {
        let place = place.clamp(0.0, 1.0);
        if self.stops.is_empty() {
            return self.snap(self.min + place * (self.max - self.min));
        }
        self.stops[(place * (self.stops.len() - 1) as f64).round() as usize]
    }

    /// As [`Scale::at`], but near what is usual it is that: `near` is how near, as a share of the slider. It is
    /// never more than a step, or the values beside it could not be chosen.
    pub fn caught(&self, place: f64, near: f64) -> f64 {
        let near = near.min(self.step / (self.max - self.min));
        self.usual.filter(|usual| (self.place(*usual) - place).abs() <= near).unwrap_or_else(|| self.at(place))
    }

    /// Where a slider goes that was at `had` and is moved to `to`. One that was set past its end elsewhere, such
    /// as a volume of 125%, stays there: more of it would make it less.
    pub fn moved(&self, had: f64, to: f64) -> f64 {
        if had > self.max && to >= self.max || had < self.min && to <= self.min { had } else { to }
    }

    /// The value some steps up or down from one.
    pub fn stepped(&self, from: f64, steps: f64) -> f64 {
        if steps > 0.0 && from > self.max || steps < 0.0 && from < self.min {
            return from;
        }
        if self.stops.is_empty() {
            return self.snap(from + steps * self.step);
        }
        let count = steps.abs().round().max(1.0) as usize - 1;
        let next = if steps > 0.0 {
            self.stops.iter().filter(|&&stop| stop > from).nth(count).or(self.stops.last())
        } else {
            self.stops.iter().rev().filter(|&&stop| stop < from).nth(count).or(self.stops.first())
        };
        *next.unwrap_or(&from)
    }

    fn snap(&self, v: f64) -> f64 {
        let v = (self.min + ((v - self.min) / self.step).round() * self.step).clamp(self.min, self.max);
        // Without this 0.1 steps end in 0.30000000000000004.
        (v * 10_000.0).round() / 10_000.0
    }
}

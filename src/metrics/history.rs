//! How a metric went over time, and how that is asked for.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::Metric;

/// How a metric went over time. A step without a point was not recorded.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct History {
    /// The time asked for, in Unix milliseconds.
    pub from: i64,
    pub to: i64,
    pub step_ms: i64,
    /// By item: when a step begins, then its average, minimum and maximum.
    pub points: BTreeMap<String, Vec<[f64; 4]>>,
}

impl History {
    /// Whether it is as long as this chart.
    pub(super) fn fits(&self, chart: &Chart) -> bool {
        (self.to - self.from - chart.span_ms).abs() < 1000
    }
}

/// What a page charts, and how it is asked for again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chart {
    pub metric: Metric,
    /// How far back it goes, in milliseconds, and in how many steps.
    pub span_ms: i64,
    pub points: u32,
}

impl Chart {
    /// Seconds between asking for it again: about one step.
    pub(super) fn every(&self) -> f64 {
        (self.span_ms as f64 / 1000.0 / f64::from(self.points.max(1))).clamp(10.0, 120.0)
    }
}

//! The charts of the open page.

use super::Feed;
use atmos_metrics::view::Plot;

impl Feed {
    /// How a metric went over the time that was chosen. None while it is on its way.
    pub fn chart(&self, metric: &str) -> Option<&Plot> {
        self.charts.get(metric)
    }
}

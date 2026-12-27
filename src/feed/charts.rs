//! The charts that were told last, which are those of the open page.

use super::Feed;
use atmos_protocol::view::Plot;

impl Feed {
    /// How a metric went over the time that was chosen. None while it is on its way.
    pub fn chart(&self, metric: &str) -> Option<&Plot> {
        self.charts.get(metric)
    }
}

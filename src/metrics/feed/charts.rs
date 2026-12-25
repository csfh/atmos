//! The charts of the open page, and those that were open before.

use super::Feed;
use crate::metrics::Metric;
use crate::metrics::history::{Chart, History};

impl Feed {
    /// Has exactly these charts, as they were when they were last open.
    pub fn open_charts(&mut self, charts: &[Chart]) {
        if self.charts != charts {
            for (metric, history) in std::mem::take(&mut self.history) {
                if charts.iter().any(|c| c.metric == metric) {
                    self.history.insert(metric, history);
                } else if let Ok(history) = history {
                    self.kept_charts.insert(metric, history);
                }
            }
            for chart in charts {
                if !self.history.contains_key(&chart.metric)
                    && let Some(history) = self.kept_charts.remove(&chart.metric).filter(|h| h.fits(chart))
                {
                    self.history.insert(chart.metric, Ok(history));
                }
            }
            self.charts = charts.to_vec();
            self.coming.clear();
            self.charts_due = 0.0;
        }
    }

    /// Keeps the charts of an open page current, and the others as they are.
    pub fn follow_charts(&mut self, charts: &[Chart], clock: f64) {
        self.open_charts(charts);
        let Some(link) = self.link.as_ref().filter(|_| clock >= self.charts_due && !self.charts.is_empty()) else {
            return;
        };
        self.charts_due = clock + self.charts.iter().map(Chart::every).fold(f64::MAX, f64::min);
        link.chart(&self.charts);
    }

    /// Asks once how a metric went lately, whatever is charted.
    pub fn look_back(&self, chart: &Chart) {
        if let Some(link) = &self.link {
            link.past(chart);
        }
    }

    pub fn take_past(&mut self) -> Option<History> {
        self.past.take()
    }

    /// The history of an open chart. None while it is on its way.
    pub fn history(&self, metric: Metric) -> Option<Result<&History, &str>> {
        self.history.get(&metric).map(|found| found.as_ref().map_err(String::as_str))
    }

    /// Puts what was asked for in place, for tests.
    pub fn put_past(&mut self, history: History) {
        self.past = Some(history);
    }

    /// Puts a history in place, for tests.
    pub fn put_history(&mut self, metric: Metric, history: Result<History, String>) {
        self.history.insert(metric, history);
    }
}

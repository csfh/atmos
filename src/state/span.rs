//! How far back the charts go.

use super::AppState;
use crate::metrics::Metric;

/// How far back the charts go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Span {
    Hour,
    #[default]
    Day,
    Month,
}

impl Span {
    pub const ALL: [Span; 3] = [Span::Hour, Span::Day, Span::Month];

    /// The one that is this long, in milliseconds.
    pub fn of(length: i64) -> Option<Span> {
        Span::ALL.into_iter().find(|span| (span.steps().0 - length).abs() < 1000)
    }

    pub fn label(self) -> &'static str {
        match self {
            Span::Hour => "Hour",
            Span::Day => "Day",
            Span::Month => "Month",
        }
    }

    /// As the setting has it.
    pub fn name(self) -> &'static str {
        match self {
            Span::Hour => "hour",
            Span::Day => "day",
            Span::Month => "month",
        }
    }

    pub fn from_name(name: &str) -> Option<Span> {
        Span::ALL.into_iter().find(|span| span.name() == name)
    }

    /// Where a chart starts.
    pub fn ago(self) -> &'static str {
        match self {
            Span::Hour => "An hour ago",
            Span::Day => "24 hours ago",
            Span::Month => "30 days ago",
        }
    }

    /// The time in the middle of it.
    pub fn half_ago(self) -> &'static str {
        match self {
            Span::Hour => "30 minutes ago",
            Span::Day => "12 hours ago",
            Span::Month => "15 days ago",
        }
    }

    /// Its length in milliseconds, and how many steps a chart of it has.
    pub fn steps(self) -> (i64, u32) {
        const HOUR: i64 = 60 * 60 * 1000;
        match self {
            Span::Hour => (HOUR, 180),
            Span::Day => (24 * HOUR, 288),
            Span::Month => (30 * 24 * HOUR, 360),
        }
    }
}

/// What somebody looks at in the charts.
#[derive(Default)]
pub struct Charts {
    /// The chart under the pointer, and where along it the pointer is, from 0 to 1.
    pub hovered: Option<(Metric, f32)>,
    /// Whether the keyboard put it there and not the pointer, and the chart it was last used on.
    pub by_keys: bool,
    pub last: Option<Metric>,
    /// Processor usage of the last two minutes, latest last, each with when it was read.
    pub recent: Vec<(i64, f32)>,
}

/// How far back the recent samples of processor usage go, in milliseconds.
pub const RECENT: i64 = 120_000;

/// What one point of them stands for. atmosd reads the processor this often while no window is open.
pub const RECENT_STEP: i64 = 10_000;

impl AppState {
    /// Closes what the keyboard opened on a chart. Says whether there was anything.
    pub fn close_reading(&mut self) -> bool {
        let open = std::mem::take(&mut self.charts.by_keys);
        if open {
            self.charts.hovered = None;
        }
        open
    }
}

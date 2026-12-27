//! What somebody looks at in the charts.

use super::AppState;

#[derive(Default)]
pub struct Charts {
    /// The chart under the pointer, by what it is of, and where along it the pointer is, from 0 to 1.
    pub hovered: Option<(String, f32)>,
    /// Whether the keyboard put it there and not the pointer, and the chart it was last used on.
    pub by_keys: bool,
    pub last: Option<String>,
}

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

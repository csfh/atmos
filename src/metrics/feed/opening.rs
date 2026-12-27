//! How the last window looked, which atmosd has kept for this one.

use std::time::{Duration, Instant};

use super::Feed;
use crate::metrics::{Metric, State};

/// How long a window may wait for it before it opens. Mostly that takes a few milliseconds, or fifty where atmosd
/// has to be started.
const PATIENCE: Duration = Duration::from_millis(400);

impl Feed {
    /// Waits until there is [`Feed::last_window`], and what these are, unless that takes too long.
    pub fn wait_for(&mut self, settings: &[Metric]) {
        let until = Instant::now() + PATIENCE;
        loop {
            // The first look at the news is what follows this.
            let news = self.receive();
            self.given |= news;
            let read = settings.iter().all(|&metric| self.get(metric).state != State::Pending);
            let known = self.last_window.is_some() && read || self.lost.is_some();
            let left = until.saturating_duration_since(Instant::now());
            if known || !self.link.as_ref().is_some_and(|link| link.wait(left)) {
                return;
            }
        }
    }

    /// How the last window looked, once atmosd has said so.
    pub fn last_window(&mut self) -> Option<String> {
        self.last_window.take()
    }

    /// Has atmosd keep how this one looks. False while that can't be, as when it isn't known how the last one did,
    /// which would be lost.
    pub fn keep_window(&mut self, text: &str) -> bool {
        self.link.as_ref().is_some_and(|link| link.keep_window(text))
    }
}

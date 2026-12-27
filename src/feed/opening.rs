//! What a window waits for before it opens, so that nothing moves right after.

use std::time::{Duration, Instant};

use super::Feed;

/// How long that may take. Mostly it is a few milliseconds.
const PATIENCE: Duration = Duration::from_millis(400);
/// How long a page may take that is opened from another, before it is drawn with nothing on it.
const MOMENT: Duration = Duration::from_millis(50);

impl Feed {
    /// Waits until what is around the pages is known, and the page itself.
    pub fn wait_to_open(&mut self) {
        self.wait(PATIENCE, |feed| feed.known && feed.page().is_some());
    }

    /// Waits until something of the open page is known.
    pub fn wait_for_page(&mut self) {
        self.wait(MOMENT, |feed| feed.page().is_some());
    }

    fn wait(&mut self, patience: Duration, there: impl Fn(&Feed) -> bool) {
        let until = Instant::now() + patience;
        while !there(self) && self.lost.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if !self.peer.as_ref().is_some_and(|peer| peer.wait(left)) {
                return;
            }
            self.catch_up();
        }
    }
}

//! What a window waits for before it opens, so that nothing moves right after.

use std::time::{Duration, Instant};

use super::Feed;

/// How long that may take. Mostly it is a few milliseconds.
const PATIENCE: Duration = Duration::from_millis(400);
/// How long a page may take that is opened from another, before it is drawn with nothing on it.
const MOMENT: Duration = Duration::from_millis(50);

impl Feed {
    /// Waits until what is around the pages is known, the page itself, and how the last window looked.
    pub fn wait_to_open(&mut self) {
        self.wait(PATIENCE, |feed| feed.known && feed.last_window.is_some() && feed.page().is_some());
    }

    /// Waits until something of the open page is known.
    pub fn wait_for_page(&mut self) {
        self.wait(MOMENT, |feed| feed.page().is_some());
    }

    fn wait(&mut self, patience: Duration, there: impl Fn(&Feed) -> bool) {
        let until = Instant::now() + patience;
        while !there(self) && self.lost.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if !self.link.as_ref().is_some_and(|link| link.wait(left)) {
                return;
            }
            // It isn't drawn yet, so whoever looks for news next has to be told of it.
            let news = self.receive();
            self.given |= news;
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

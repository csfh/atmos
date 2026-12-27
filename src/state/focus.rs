//! Where the keyboard is.

use std::collections::BTreeMap;

use super::AppState;
use crate::feed::Work;

#[derive(Default)]
pub struct Focus {
    /// Where the focus last was that can be told, and what was built then. It is one step further
    /// now at most, and what has it must stay built.
    pub key: Option<String>,
    /// How changes went, for the controls to say it as the focus comes back to them. A screen reader
    /// reads out what changes about the focused control, and that a change is over is announced
    /// already. So this is brought up to date only once the focus has moved.
    pub known: BTreeMap<String, Work>,
    /// The focus is moving, and when `known` is due for that.
    pub moving: bool,
    pub known_at: Option<f64>,
}

impl AppState {
    /// Remembers where the focus is, or where it is just leaving.
    pub fn note_focus(&mut self, key: Option<&str>) {
        self.focus.key = key.map(Into::into);
        self.long.built = self.long.in_view.clone();
    }

    /// Lets the controls say how their last changes went. Says whether any now says something else.
    pub fn know(&mut self) -> bool {
        let known = self.feed.over().map(|(key, work)| (key.clone(), work.clone())).collect();
        self.focus.known_at = None;
        std::mem::replace(&mut self.focus.known, known) != self.focus.known
    }
}

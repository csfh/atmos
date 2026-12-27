//! Keeps what the next window opens like: the room that lists take.

use crate::state::AppState;
use crate::ui::{charts, page};

/// Remembers the room that the lists of the page take, once for each time it is opened.
pub(super) fn measure(s: &mut AppState) {
    // Some lists are made of several readings.
    let whole = s.feed.page().is_some_and(|page| page.waiting() == 0);
    let new: Vec<_> = if whole { page::rooms(s).collect() } else { Vec::new() };
    let new: Vec<_> = new.into_iter().filter(|(key, _)| !s.page.measured.contains(key)).collect();
    let legends = charts::legends(s);
    if !legends.is_empty() {
        s.memory.remember_lists(legends);
    }
    if !new.is_empty() {
        s.page.measured.extend(new.iter().map(|(key, _)| key.clone()));
        s.memory.remember_lists(new);
    }
}

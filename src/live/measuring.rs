//! Keeps what the next window opens like: the room that lists take, the size of the text, the corners, and the theme.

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

pub(super) fn remember(s: &mut AppState) {
    let look = &s.feed.frame().look;
    if let Some(size) = look.text_size {
        s.memory.remember_text_size(size);
    }
    if let Some(px) = look.rounding {
        s.memory.remember_rounding(px);
    }
    if !look.colors.is_empty() {
        let used = |name: &&String| matches!(name.as_str(), "background" | "foreground" | "accent");
        let kept = look.colors.keys().filter(used).map(|name| (name.clone(), look.colors[name].clone()));
        s.memory.remember_colors(kept.collect());
    }
}

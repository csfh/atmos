//! The keyboard shortcuts of the window.

mod scrolling;
mod stepping;

use atmos_protocol::Shortcut;
use rune::{Key, KeyEvent, Mods, Tx};

use super::focus::{focused, note_tab};
use super::shortcut;
use crate::feed::Turn;
use crate::state::AppState;

use scrolling::nudge;
pub(super) use scrolling::scroll;
pub(super) use stepping::{step, to_top};

/// What the keys do that nothing else in the window has taken.
pub fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    note_tab(s, ev, tx);
    let focused = focused(tx);
    let in_page = focused.is_some_and(|key| !key.contains("nav-"));
    // In the sidebar and in a search, arrows walk the list. Whoever is anywhere else reads the page.
    let in_list = !in_page && (focused.is_some() || s.searching());
    // On the page, Space presses what has the focus.
    if (!in_page || matches!(ev.key, Key::PageDown | Key::PageUp)) && scroll(s, ev, tx) {
        return true;
    }
    let plain = ev.mods == Mods::default();
    if let Some(shortcut) = shortcut::pressed(ev) {
        return run(s, shortcut, tx);
    }
    match &ev.key {
        Key::Escape if s.search.open || !s.search.query.is_empty() => s.clear_search(),
        Key::Escape if s.tips.on.is_some() => s.tips.on = None,
        Key::Down if in_list && plain => return step(s, 1, tx),
        Key::Up if in_list && plain => return step(s, -1, tx),
        Key::Down | Key::Up if plain => return nudge(s, ev, tx),
        _ => return false,
    }
    // Whoever works from the keyboard doesn't wait for anything to move.
    tx.instant();
    true
}

/// Does what a shortcut is for, and says whether there was anything to do.
fn run(s: &mut AppState, shortcut: Shortcut, tx: &mut Tx) -> bool {
    // These do their work once, however long the key is held. A text goes on with its own way back.
    let once =
        matches!(shortcut, Shortcut::Sidebar | Shortcut::Favorite | Shortcut::Keep | Shortcut::Undo | Shortcut::Redo);
    if once && tx.key_repeat() {
        return !s.typing();
    }
    match shortcut {
        Shortcut::Search => s.open_search(),
        Shortcut::SearchList => s.search_list(None),
        Shortcut::Shortcuts => s.show_shortcuts(),
        Shortcut::Back => s.go_back(false),
        Shortcut::Forward => s.go_back(true),
        Shortcut::NextPage => return step(s, 1, tx),
        Shortcut::PreviousPage => return step(s, -1, tx),
        Shortcut::Favorite => return s.star_page(),
        Shortcut::Sidebar => {
            tx.instant();
            return s.fold_sidebar();
        }
        // There is little time to get to the bar that asks, which is last on the page.
        Shortcut::Keep => return s.answer_trial(true),
        Shortcut::Undo => return s.answer_trial(false) || s.take_back(Turn::Undo),
        Shortcut::Redo => return s.take_back(Turn::Redo),
    }
    // Whoever works from the keyboard doesn't wait for anything to move.
    tx.instant();
    true
}

//! The keyboard shortcuts of the window.

use rune::{Key, KeyEvent, Mods, Spring, Tx};

use super::focus::{focused, note_tab};
use super::kit::{self};
use crate::hub::Hub;
use crate::metrics::Turn;
use crate::pages::{Found, Shortcut};
use crate::state::{AppState, page_key};

/// Goes back to the top of a page that is chosen while it is open.
pub(super) fn to_top(s: &AppState, page: Option<Hub>, tx: &mut Tx) {
    if page == Some(s.active_hub) {
        tx.scroll_to_y(page_key(s.active_hub), 0.0);
    }
}

/// Moves through what the sidebar lists: the highlight through the results of a search, or else
/// from page to page.
pub(super) fn step(s: &mut AppState, by: isize, tx: &mut Tx) -> bool {
    tx.instant();
    if s.searching() {
        let found = s.found();
        let to = s.highlighted(&found).saturating_add_signed(by).min(found.len().saturating_sub(1));
        if let Some(found) = found.get(to) {
            tx.scroll_into_view_in("nav-scroll", found.row());
            s.search.row = Some(found.row());
        }
        return true;
    }
    // From the last to the first, as the arrows do in the sidebar.
    let at = Hub::ALL.iter().position(|&hub| hub == s.active_hub).unwrap_or(0) as isize;
    s.walk(Hub::ALL[(at + by).rem_euclid(Hub::ALL.len() as isize) as usize]);
    true
}

/// Scrolls the page with the keys that do so in a browser. Rune does it from a control in the page,
/// but a page that was just opened has the focus nowhere, or in the sidebar.
pub(super) fn scroll(s: &AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let page = page_key(s.active_hub);
    let plain = Mods { shift: false, ..ev.mods } == Mods::default();
    if !plain || s.overlay.is_some() {
        return false;
    }
    // In the sidebar it opens a page, unless that is open.
    let nothing_to_open = focused(tx).is_none_or(|key| key.strip_prefix("nav-") == Some(s.active_hub.slug()));
    match &ev.key {
        Key::PageDown => turn_page(s, 1.0, tx),
        Key::PageUp => turn_page(s, -1.0, tx),
        Key::Text(t) if t == " " && nothing_to_open => turn_page(s, if ev.mods.shift { -1.0 } else { 1.0 }, tx),
        Key::Home => tx.scroll_to_y(page, 0.0),
        Key::End => tx.scroll_to_bottom(page),
        _ => return false,
    }
    true
}

/// Scrolls by nearly what shows of the page, so that a row that was cut off at the one end is whole at the other,
/// also below the headings of a list that stay there. Rune would leave a tenth, which in a low window is less.
fn turn_page(s: &AppState, by: f32, tx: &mut Tx) {
    let ([at, most], shows) = (s.scroll.at.get(), s.scroll.height.get());
    let far = (shows - kit::LOW_ROW - kit::TALL_ROW).max(shows / 2.0);
    tx.scroll_to_instant(page_key(s.active_hub), 0.0, (at + by * far).clamp(0.0, most.max(0.0)));
}

/// Scrolls the page a little with an arrow, wherever in it the focus is. Pressed again before it is there, it
/// goes on from where it was going.
fn nudge(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    /// About a row of settings.
    const STEP: f32 = 60.0;
    if s.overlay.is_some() {
        return false;
    }
    let [at, most] = s.scroll.at.get();
    let under_way = |&(from, to): &(f32, f32)| from.min(to) < at && at < from.max(to);
    let from = s.scroll.gliding.filter(under_way).map_or(at, |(_, to)| to);
    let to = (from + if ev.key == Key::Down { STEP } else { -STEP }).clamp(0.0, most.max(0.0));
    s.scroll.gliding = Some((at, to));
    tx.scroll_to_with(page_key(s.active_hub), 0.0, to, Spring::new(0.18, 0.0));
    true
}

/// Window shortcuts, the ones the Keybindings hub lists.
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
    if let Some(shortcut) = Shortcut::of(ev) {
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
        Shortcut::Shortcuts => s.go(&Found::own_shortcuts()),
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

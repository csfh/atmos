//! Follows the focus as the keys move it.

use rune::{Key, KeyEvent, Tx};

use super::focused;
use super::landing::{ARRIVING, LANDING};
use crate::state::{AppState, Landing, Ringed};

/// Nothing is seen at the start of a page, so Tab must not come by there once the focus is elsewhere.
fn leave_start(s: &mut AppState, there: bool) {
    s.arrival.landing.take_if(|landing| *landing == Landing::Start && !there);
}

/// Tab moves the focus, and only says from where. It is heard here before it does.
pub(in crate::ui) fn note_tab(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        leave_start(s, tx.focused() == Some(LANDING));
        s.tips.on = None;
        s.focus.moving = true;
        s.select_fields();
        s.note_focus(tx.focused());
    }
    false
}

/// Shows the tooltip of what the keys have just moved the focus to. That is known once they are
/// released. Held down, they pass by a lot that nobody needs to be told about.
pub(in crate::ui) fn note_arrival(s: &mut AppState, ev: &KeyEvent, tx: &Tx) -> bool {
    if ev.key == Key::Tab {
        leave_start(s, tx.focused() == Some(LANDING));
    }
    if ev.key == Key::Enter && std::mem::take(&mut s.arrival.pressed) {
        // To Rune, Return isn't a key that moves the focus, but here it has.
        s.arrival.ringed = focused(tx).map(|key| Ringed::Control(key.into()));
        s.arrival.hasty = tx.focused() == Some(ARRIVING);
        return s.arrival.ringed.is_some();
    }
    let elsewhere = |ringed: &mut Ringed| match ringed {
        Ringed::Control(key) => tx.focused() != Some(key.as_str()),
        Ringed::In(row, _) => !tx.focused().is_some_and(|key| key.starts_with(row.as_str())),
    };
    let ringed = s.arrival.ringed.take_if(elsewhere).is_some();
    if ev.key == Key::Tab {
        s.toasts.reached = tx.focused().is_some_and(|key| key.starts_with("toast-"));
        // From a dialog or a menu it goes back to where it was.
        if s.overlay.is_none() {
            s.reach(tx.focused());
        }
    }
    let arrows = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down) && s.tips.on.is_some();
    let Some(key) = tx.focused().filter(|_| ev.key == Key::Tab || arrows) else { return ringed };
    s.tips.on = Some(key.into());
    // Or else it isn't drawn.
    true
}

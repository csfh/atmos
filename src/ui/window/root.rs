//! What hears of all that happens in the window.

use rune::{El, Key, KeyEvent, Phase, PointerButton, PointerEvent, Tx, el};

use crate::state::AppState;
use crate::ui::focus::{note_arrival, note_tab};

/// `over` is whether the sidebar is over the page.
pub(super) fn root(s: &AppState, over: bool) -> El {
    // The pointer takes over from the keyboard, as in menus.
    let keyboard = s.charts.by_keys || s.toasts.reached || s.still.reached.is_some() || s.arrival.ringed.is_some();
    let root = el().key("atmos").role("window");
    let root = if keyboard { root.on_pointer_move_local(take_over) } else { root.on_pointer_move_local(stir) };
    root.on_key(note_tab)
        .on_key_up(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            // The keyboard has gone on to the page, which must not stay covered.
            let left = |key: &str| !(key == "search" || key == "clear" || key.starts_with("nav-"));
            if over && ev.key == Key::Tab && tx.focused().is_some_and(left) {
                s.clear_search();
            }
            note_arrival(s, ev, tx)
        })
        // The buttons at the side of a mouse.
        .pointer_buttons([PointerButton::Back, PointerButton::Forward])
        .on_drag(|s: &mut AppState, drag, tx| {
            if drag.phase == Phase::Down {
                match tx.button() {
                    PointerButton::Back => s.go_back(false),
                    PointerButton::Forward => s.go_back(true),
                    _ => {}
                }
            }
        })
        // Much of what the pages start goes on in a terminal, and has changed things by now.
        .on_window_focus(|s: &mut AppState, here, _| {
            s.away = !here;
            if here {
                s.feed.refresh();
            } else {
                s.settle_nudge();
            }
        })
}

fn take_over(s: &mut AppState, at: PointerEvent, _: &mut Tx) {
    s.stir((at.window_x, at.window_y));
    s.arrival.ringed = None;
    s.toasts.reached = false;
    s.still.reached = None;
    s.hold_rows();
    s.close_reading();
}

fn stir(s: &mut AppState, at: PointerEvent, tx: &mut Tx) {
    let first = s.still.stirred.get().is_none();
    if s.stir((at.window_x, at.window_y)) && first {
        s.hold_rows();
    }
    // Nothing looks different for it.
    tx.live_only();
}

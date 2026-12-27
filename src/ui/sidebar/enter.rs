//! Return in the search of the sidebar.

use rune::Tx;

use crate::state::AppState;
use crate::ui::keys::to_top;

/// Opens the result that Return was pressed for, once it is found. Says whether it did.
pub fn enter(s: &mut AppState, tx: &mut Tx) -> bool {
    let here = s.active_hub;
    let Some(page) = s.enter() else { return false };
    if page == Some(here) {
        // It is at its top when it is chosen again.
        to_top(s, here, tx);
    }
    tx.instant();
    true
}

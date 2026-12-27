//! Goes from page to page, and from result to result of a search.

use atmos_protocol::Hub;
use rune::Tx;

use crate::state::{AppState, page_key, result_key};

/// Goes back to the top of a page that is chosen while it is open.
pub(in crate::ui) fn to_top(s: &AppState, page: Hub, tx: &mut Tx) {
    if page == s.active_hub {
        tx.scroll_to_y(page_key(page), 0.0);
    }
}

/// Moves through what the sidebar lists: the highlight through the results of a search, or else
/// from page to page.
pub(in crate::ui) fn step(s: &mut AppState, by: isize, tx: &mut Tx) -> bool {
    tx.instant();
    if s.searching() {
        let found = s.found();
        let to = s.highlighted().saturating_add_signed(by).min(found.len().saturating_sub(1));
        if let Some(row) = found.get(to).map(result_key) {
            tx.scroll_into_view_in("nav-scroll", row.clone());
            s.search.row = Some(row);
        }
        return true;
    }
    // From the last to the first, as the arrows do in the sidebar.
    let at = Hub::ALL.iter().position(|&hub| hub == s.active_hub).unwrap_or(0) as isize;
    s.walk(Hub::ALL[(at + by).rem_euclid(Hub::ALL.len() as isize) as usize]);
    true
}

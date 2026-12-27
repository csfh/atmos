//! Where the focus goes once a change is answered.

use atmos_protocol::view::{Pick, Trial};

use super::bar_key;
use crate::state::{AppState, page_key, row_key, safe};

/// What gets the focus when a bar goes that has it: the next bar, or else the one before it, or else what made the
/// change, if that is on this page.
pub(super) fn after(s: &AppState, trials: &[Trial], i: usize) -> String {
    match trials.get(i + 1).or_else(|| trials[..i].last()) {
        Some(next) => bar_key(next),
        None => made_with(s, &trials[i]).unwrap_or_else(|| page_key(s.active_hub)),
    }
}

/// The key of the control that a change was made with, or of the row that has it.
fn made_with(s: &AppState, trial: &Trial) -> Option<String> {
    let made = &trial.made;
    let spot = s.feed.page().filter(|_| made.page == s.active_hub.slug())?.at(made)?;
    let Some(row) = spot.row else { return Some(safe(&spot.item.key)) };
    let own = row_key(&spot.item.key, row);
    // One action can set several of them, such as the resolution of a display and its refresh rate.
    let its = |pick: &&Pick| pick.does.key == made.key;
    let named = row.picks.iter().filter(its).find(|pick| pick.label == made.setting);
    Some(safe(&match named.or_else(|| row.picks.iter().find(its)) {
        Some(pick) if pick.label.is_empty() => format!("{own}-trigger"),
        Some(pick) => format!("{own} {}-trigger", pick.label),
        None => own,
    }))
}

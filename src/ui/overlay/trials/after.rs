//! Where the focus goes once a change is answered.

use atmos_metrics::view::Trial;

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
    Some(safe(&match row.picks.iter().find(|pick| pick.does.key == made.key) {
        Some(pick) if pick.label.is_empty() => format!("{own}-trigger"),
        Some(pick) => format!("{own} {}-trigger", pick.label),
        None => own,
    }))
}

//! Where the focus goes from a row that is gone.

use super::gathered::Shown;
use crate::state::{AppState, page_key, row_key, safe};

/// What gets the focus when something goes that has it, such as an entry that is removed: the next entry `after` it
/// that can take it, or the one `before`. Without any it is the page, or else Tab would start over.
pub(in crate::ui::page) fn heir(s: &AppState, list: &str, before: &[Shown], after: &[Shown]) -> String {
    let can = |row: &&Shown| !row.heads && row.entry.is_pressable();
    match after.iter().find(can).or_else(|| before.iter().rfind(can)) {
        Some(row) => safe(&row_key(list, row.entry)),
        None => page_key(s.active_hub),
    }
}

//! What there is to say of a list besides its rows.

use rune::El;

use crate::feed::{Item, Work};
use crate::state::{AppState, safe};
use crate::ui::kit::{Ui, note_row};

/// Why it couldn't be read, or is old.
pub(in crate::ui::page) fn remark_row(u: &Ui, item: &Item) -> Option<El> {
    let remark = item.remark.as_ref()?;
    let says = if has_told(u.s, &remark.why) { &remark.brief } else { &remark.says };
    Some(note_row(u.p, &safe(&item.key), says))
}

/// Whether a button of the page, such as the one that reads the list again, has just given this reason.
fn has_told(s: &AppState, why: &str) -> bool {
    let failed = |key: &str| matches!(s.feed.work(key), Some(Work::Failed(reason, _)) if reason == why);
    let buttons = s.feed.items().flat_map(|item| &item.buttons);
    buttons.filter_map(|button| button.does.as_ref()).any(|does| failed(&does.key))
}

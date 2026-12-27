//! What a list that its page is there for shows without rows.

use rune::El;

use crate::feed::Item;
use crate::state::safe;
use crate::ui::icons;
use crate::ui::kit::{Ui, maybe_nothing, nothing};

/// None if it has some, or if a line says why it hasn't.
pub(in crate::ui::page) fn unfilled(u: &Ui, item: &Item) -> Option<El> {
    let list = item.list.as_ref().filter(|list| !list.filled.is_empty())?;
    let hub = u.s.active_hub;
    let key = safe(&format!("{} nothing", item.key));
    if u.awaits(item.reading) {
        let had = u.s.memory.room(hub, &item.key)?;
        return (had.rows == 0).then(|| maybe_nothing(u.p, &key));
    }
    let empty = !item.reading && item.rows.is_empty() && item.remark.is_empty();
    empty.then(|| nothing(u.p, &key, icons::hub(hub), &list.none, &list.filled))
}

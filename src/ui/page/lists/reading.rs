//! What stands in for the rows of a list that is still being read.

use atmos_protocol::view::Listed;
use rune::El;

use super::heads::heads_row;
use crate::feed::Item;
use crate::memory::Room;
use crate::state::{SEARCHED, safe};
use crate::ui::kit::{Ui, note_row, skeleton_items};
use crate::ui::page::entry::Beside;

/// As many rows as it had the last time.
pub(super) fn still_read(u: &Ui, item: &Item, list: &Listed) -> Vec<El> {
    if u.s.alone() {
        return vec![note_row(u.p, &safe(&item.key), "Couldn't be read.")];
    }
    let room = u.s.memory.room(u.s.active_hub, &item.key);
    if room == Some(Room::NONE) {
        return Vec::new();
    }
    let searched = !list.find.is_empty();
    let mut out = skeleton_items(u.p, &item.key, searched, room);
    if let Some(heads) = list.heads.as_ref().filter(|_| room.is_none_or(|room| room.rows > 0)) {
        // Below the search, which is there if there is one row too many.
        let rows = room.map_or(out.len(), |room| room.rows);
        let above = usize::from(searched && rows > SEARCHED + 1);
        // Where its numbers will be depends on the buttons after them.
        let beside = heads.amount.is_empty().then(Beside::default);
        out.insert(above, heads_row(u, item, heads, beside.as_ref(), false));
    }
    out
}

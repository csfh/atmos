//! A list with a card for each of its rows, as each has the same settings as the others.

use std::rc::Rc;

use rune::El;

use super::entry::{Beside, entry_rows};
use super::lists::{Shown, entries};
use crate::feed::Item;
use crate::state::safe;
use crate::ui::kit::{Ui, note_row, rows, skeleton_cards};

pub(super) fn cards(u: &Ui, item: &Rc<Item>) -> Vec<El> {
    let had = u.s.memory.room(u.s.active_hub, &item.key);
    if u.awaits(item.reading) && had.is_none_or(|room| room.rows > 0) {
        return skeleton_cards(u, &item.key, had);
    }
    if item.rows.is_empty() {
        // A note.
        let all = entries(u, item).into_iter().enumerate();
        return all.map(|(i, row)| rows(u.p, vec![row]).key(format!("unread-{i}"))).collect();
    }
    let remark = (!item.remark.is_empty()).then(|| note_row(u.p, &safe(&item.key), &item.remark));
    let beside = Beside::of(u.p, &item.rows);
    let all: Vec<_> = item.rows.iter().map(Shown::row).collect();
    let card = |i: usize| {
        let own = entry_rows(u, &item.key, &all, i, &beside);
        rows(u.p, own).key(safe(&format!("card {}", item.rows[i].key)))
    };
    let remark = remark.map(|remark| rows(u.p, vec![remark]).key("remark"));
    remark.into_iter().chain((0..all.len()).map(card)).collect()
}

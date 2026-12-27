//! The rows of a list that can change places.

use atmos_protocol::view::Entry;
use rune::El;

use crate::state::{AppState, row_key, safe};
use crate::ui::kit::{Moving, Ui, by_keys, heard};
use crate::ui::page::lists::Shown;

/// Those of a list that can be moved, by their keys, and where one is among them.
pub(super) struct Movable<'a> {
    keys: Vec<&'a str>,
    pub(super) at: usize,
}

impl<'a> Movable<'a> {
    /// None for one that can't be.
    pub(super) fn of(all: &[Shown<'a>], entry: &Entry) -> Option<Movable<'a>> {
        entry.moves.as_ref()?;
        let keys: Vec<_> = all.iter().filter(|row| row.entry.moves.is_some()).map(|row| &*row.entry.key).collect();
        let at = keys.iter().position(|key| *key == entry.key)?;
        Some(Movable { keys, at })
    }

    pub(super) fn count(&self) -> usize {
        self.keys.len()
    }

    pub(super) fn rows(&self, u: &Ui, list: &str) -> Moving {
        let keys = self.keys.iter().map(|key| safe(&format!("{list} {key}"))).collect();
        let (list, all) = (list.to_string(), self.keys.iter().map(ToString::to_string).collect::<Vec<_>>());
        Moving::of(u, keys, move |s: &mut AppState, at, to| s.move_row(&list, &all[at], to))
    }

    /// The row at the place that it has while one of them is dragged. The keyboard moves it, too.
    pub(super) fn moved(&self, u: &Ui, moving: &Moving, list: &str, entry: &Entry, row: El) -> El {
        u.lines.replace(moving.lines.clone());
        let last = u.s.hand.moved_row.as_ref().filter(|last| last.list == list && last.row == entry.key);
        let said = last.map(|last| last.says.clone()).unwrap_or_default();
        let (at, own) = (self.at, safe(&row_key(list, entry)));
        let (list, key) = (list.to_string(), entry.key.clone());
        let row = row.on_key(by_keys(move |s, by, tx| {
            if let Some(to) = at.checked_add_signed(by) {
                s.move_row(&list, &key, to);
                tx.scroll_into_view(own.clone());
            }
        }));
        moving.place(u.p, at, row.child(heard(said)))
    }
}

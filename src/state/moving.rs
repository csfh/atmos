//! Rows that somebody moves to another place in their list.

use super::AppState;

/// Where something is among others now that it was moved, for who only hears it.
pub fn moved_to(name: &str, place: usize, count: usize) -> String {
    format!("{name}, {place} of {count}")
}

/// A row of a list that was moved, and what is said of it.
#[derive(Clone, PartialEq, Debug)]
pub struct MovedRow {
    pub list: String,
    pub row: String,
    pub says: String,
}

impl AppState {
    /// Where a row is among those of its list that can be moved, and how many these are.
    pub fn place_in(&self, list: &str, row: &str) -> Option<(usize, usize)> {
        let item = self.feed.page()?.item(list)?;
        let movable: Vec<_> = self.steadied(item).into_iter().filter(|entry| entry.moves.is_some()).collect();
        Some((movable.iter().position(|entry| entry.key == row)?, movable.len()))
    }

    /// Has a row of a list go `to` another place among them.
    pub fn move_row(&mut self, list: &str, row: &str, to: usize) {
        let Some((_, count)) = self.place_in(list, row).filter(|(at, count)| to != *at && to < *count) else { return };
        let entry = self.feed.page().and_then(|page| page.item(list)?.rows.iter().find(|entry| entry.key == row));
        let Some((moves, name)) = entry.and_then(|entry| Some((entry.moves.clone()?, entry.name()))) else { return };
        let says = moved_to(&name, to + 1, count);
        self.hand.moved_row = Some(MovedRow { list: list.into(), row: row.into(), says });
        self.run(&moves.with("at", to.into()));
    }
}

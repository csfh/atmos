//! What the menu of a row offers: what its buttons do, moving it, and copying what it says.

use atmos_protocol::view::Entry;

use super::Line;
use crate::state::{Offer, Offering};
use crate::ui::kit::{amid, bare, copies, is_path, moves};
use crate::ui::page::buttons::acts;

impl Line<'_> {
    pub(super) fn offers(&self) -> Vec<Offering> {
        let (u, entry) = (self.u, self.entry);
        let to = |to| Offer::MoveRow { list: self.list.into(), row: entry.key.clone(), to };
        let moves = self.movable.iter().flat_map(|all| moves(all.at, all.count(), !u.s.alone(), to));
        // Whoever looks one up or types it into a terminal needs its name as it is.
        let name = ("Copy name", Offer::Copy(entry.title.clone()));
        let copies = copies([name, copied(entry, &self.detail)]);
        amid(acts(u, &self.key, entry), moves.chain(copies))
    }
}

/// What is copied of an entry besides its name, and what that is called.
fn copied(entry: &Entry, detail: &str) -> (&'static str, Offer) {
    if entry.hidden {
        return ("Copy value for 1 minute", Offer::CopyHidden(entry.copies.clone()));
    }
    // A value is copied as it is.
    if !entry.copies.is_empty() {
        return ("Copy value", Offer::Copy(entry.copies.clone()));
    }
    if !entry.code.is_empty() && detail.ends_with(&entry.code) {
        return ("Copy command", Offer::Copy(bare(&entry.code)));
    }
    // It may have something before it, such as when that crashed.
    match entry.detail.last().filter(|last| is_path(last)) {
        Some(path) => ("Copy path", Offer::Copy(bare(path))),
        None => ("Copy details", Offer::Copy(bare(detail))),
    }
}

//! Where the displays stand.

use crate::arrange::{self, Screen};
use crate::metrics::{DisplaysConnectedRow, Work};
use crate::state::AppState;

/// Displays that were moved, until atmosd says where they are now.
pub struct Arranged {
    /// The key of that change.
    pub key: String,
    pub from: Vec<Screen>,
    pub to: Vec<Screen>,
}

impl AppState {
    /// Puts the displays somewhere else.
    pub fn arrange(&mut self, from: Vec<Screen>, to: Vec<Screen>) {
        let call = arrange::ask(&to);
        self.metrics.run(&call);
        self.hand.arranged = Some(Arranged { key: call.key(), from, to });
    }

    /// Forgets where displays were moved to once they are there. It may be taken back. Says whether
    /// that changed anything.
    pub fn settle_arrangement(&mut self) -> bool {
        let there = self.hand.arranged.as_ref().is_some_and(|a| {
            self.metrics.work(&a.key) != Some(&Work::Busy)
                && a.from != arrange::screens(&self.metrics.table::<DisplaysConnectedRow>())
        });
        if there {
            self.hand.arranged = None;
        }
        there
    }
}

//! Undoing changes, making them again, and keeping those that are on trial. atmosd remembers them, and says in
//! `atmos.changes` what can be done with each. This only asks for it.

use serde_json::json;

use super::Feed;
use super::requests::{Job, Work};
use crate::metrics::AtmosChangesRow;
use crate::metrics::link::Done;

/// What can be done with a change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    Undo,
    Redo,
    /// Not to have it undone by itself.
    Keep,
}

/// What a change was made with: a setting, or an action and what it was for, as in [`Call::key`](crate::metrics::Call::key).
pub fn made_with(change: &AtmosChangesRow) -> String {
    change.item.as_ref().map_or_else(|| change.name.clone(), |item| format!("{} {item}", change.name))
}

/// The last change that was undone or made again, or why that failed.
pub type Turned = (Turn, Result<Done, String>);

impl Turn {
    const ALL: [Turn; 3] = [Turn::Undo, Turn::Redo, Turn::Keep];

    fn op(self) -> &'static str {
        match self {
            Turn::Undo => "changes.undo",
            Turn::Redo => "changes.redo",
            Turn::Keep => "changes.keep",
        }
    }

    /// The key of how it goes with this change.
    pub fn key(self, id: &str) -> String {
        format!("{} {id}", self.op())
    }
}

impl Feed {
    /// Whether nothing was asked for yet that ends the trial of this change, or that failed.
    pub fn can_turn(&self, change: &AtmosChangesRow) -> bool {
        self.turning(&change.id).is_none_or(|work| matches!(work, Work::Failed(..)))
    }

    /// How undoing this change, making it again or keeping it is going.
    pub fn turning(&self, id: &str) -> Option<&Work> {
        Turn::ALL.iter().find_map(|turn| self.work(&turn.key(id)))
    }

    /// Undoes this change, makes it again, or keeps it.
    pub fn turn(&mut self, turn: Turn, change: &AtmosChangesRow) {
        // How it went before is no news any more.
        Turn::ALL.iter().for_each(|other| self.forget(&other.key(&change.id)));
        if turn != Turn::Keep {
            self.unask(change);
        }
        self.start(Job::called(&turn.key(&change.id)), json!({"op": turn.op(), "key": change.id}));
    }

    /// Undoes the last change, or makes the one again that was undone last. How that went is in [`Feed::turned`].
    pub fn turn_last(&mut self, turn: Turn) {
        if let Some(change) = self.next(turn) {
            self.unask(&change);
        }
        self.start(Job::turning(turn.op(), turn), json!({"op": turn.op()}));
    }

    /// The control that this was changed with shows how it is, and not what was asked for.
    fn unask(&mut self, change: &AtmosChangesRow) {
        let key = made_with(change);
        self.asked.retain(|asked| asked.call.key() != key);
    }

    /// What [`Feed::turn_last`] has done since this was called last.
    pub fn turned(&mut self) -> Vec<Turned> {
        std::mem::take(&mut self.turned)
    }

    /// The change that [`Feed::turn_last`] is about, as far as is known.
    pub fn next(&self, turn: Turn) -> Option<AtmosChangesRow> {
        let word = if turn == Turn::Redo { "redo" } else { "undo" };
        self.table::<AtmosChangesRow>().into_iter().find(|change| change.next.as_deref() == Some(word))
    }

    /// The changes that are undone unless somebody keeps them, the one with the least time left first, and of two with
    /// as much the older, as atmosd has it.
    pub fn trials(&self) -> Vec<AtmosChangesRow> {
        let latest_first = self.table::<AtmosChangesRow>().into_iter();
        let mut all: Vec<_> = latest_first.rev().filter(|change| change.until.is_some()).collect();
        all.sort_by(|a, b| a.until.partial_cmp(&b.until).unwrap_or(std::cmp::Ordering::Equal));
        all
    }

    /// Forgets that changes were undone, made again or kept, once the list says so. The same one may be on trial
    /// again later.
    pub fn forget_turned(&mut self) {
        let open: Vec<_> = self.trials().into_iter().map(|change| change.id).collect();
        self.work.retain(|key, work| {
            let of_a_change = Turn::ALL.iter().any(|turn| key.starts_with(turn.op()));
            let waits = open.iter().any(|id| key.ends_with(&format!(" {id}")));
            !of_a_change || waits || !matches!(work, Work::Done(_) | Work::Partly(..))
        });
    }
}

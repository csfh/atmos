//! Undoing the last change and making it again, and keeping one that is on trial. atmosd remembers them. This only asks
//! for it.

use atmos_protocol::view::{Call, Trial};

use super::Feed;
use super::requests::Work;

/// Which way to go over the last change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    Undo,
    Redo,
}

/// What the keys begin with of all that is done with a change.
const CHANGES: &str = "changes.";

impl Turn {
    /// What does so with the last change, whichever that is.
    pub fn call(self) -> Call {
        let op = match self {
            Turn::Undo => "changes.undo",
            Turn::Redo => "changes.redo",
        };
        Call { op: op.into(), key: op.into(), ..Call::default() }
    }
}

impl Feed {
    /// What [`Turn::call`] is about, by name. Empty if there is nothing.
    pub fn next(&self, turn: Turn) -> &str {
        match turn {
            Turn::Undo => &self.frame.undo,
            Turn::Redo => &self.frame.redo,
        }
    }

    /// How it goes to keep a change that is on trial, or to undo it.
    pub fn turning(&self, trial: &Trial) -> Option<&Work> {
        [&trial.keep, &trial.undo].into_iter().find_map(|call| self.work(&call.key))
    }

    /// Whether neither was asked for yet, or that failed.
    pub fn can_turn(&self, trial: &Trial) -> bool {
        matches!(self.turning(trial), None | Some(Work::Failed(..)))
    }

    /// Forgets that changes were undone, made again or kept, once they aren't on trial any more. The same one may be
    /// again later.
    pub(super) fn forget_turned(&mut self) {
        let trials = &self.frame.trials;
        let waits = |key: &String| trials.iter().any(|trial| trial.keep.key == *key || trial.undo.key == *key);
        self.work.retain(|key, work| !key.starts_with(CHANGES) || waits(key) || !matches!(work, Work::Done(_)));
    }
}

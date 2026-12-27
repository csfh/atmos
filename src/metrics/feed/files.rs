//! Files and folders that somebody chooses. atmosd has the desktop show its dialog for them.

use serde_json::Value as Json;

use super::Feed;
use super::requests::UNSENT;
use crate::metrics::link::{self, Chosen};

impl Feed {
    /// Has somebody choose in a dialog like this. What comes of it is in [`Feed::file`].
    pub fn choose(&mut self, dialog: &Json) {
        if !self.send(link::choose(dialog)) {
            self.has_file(Chosen::Failed(UNSENT.into()));
        }
    }

    /// Takes in what came of it.
    pub fn has_file(&mut self, chosen: Chosen) {
        self.file = Some(chosen);
    }

    /// What came of the dialog, once.
    pub fn file(&mut self) -> Option<Chosen> {
        self.file.take()
    }
}

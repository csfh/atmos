//! Files and folders that somebody chooses. atmosd has the desktop show its dialog for them.

use atmos_protocol::view::File;
use serde_json::json;

use super::Feed;
use super::requests::UNSENT;
use crate::link::{self, Chosen};

impl Feed {
    /// Has somebody choose in a dialog like this. What comes of it is in [`Feed::file`].
    pub fn choose(&mut self, what: &File) {
        if !self.send(&link::choose(&json!(what))) {
            self.has_file(Chosen::Failed(UNSENT.into()));
        }
    }

    /// Takes in what came of it.
    pub(super) fn has_file(&mut self, chosen: Chosen) {
        self.file = Some(chosen);
    }

    /// What came of the dialog, once.
    pub fn file(&mut self) -> Option<Chosen> {
        self.file.take()
    }
}

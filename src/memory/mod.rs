//! The room that lists took, for the next window to open like the last one before anything is read. No more than the
//! window needs that, so it keeps it by itself. What the machine or Atmos is set to is not here: that is read anew.

mod file;

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use atmos_protocol::Hub;

/// The room a list takes: its rows, and how high they are together, without the lines between them.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Room {
    pub rows: usize,
    pub height: f32,
    /// Which of its rows are one line high, a bit for each from the first. A long list shows fewer rows than
    /// there are bits.
    #[serde(default)]
    pub low: u32,
    /// Whether its rows have icons.
    #[serde(default)]
    pub icons: bool,
}

impl Room {
    /// Of a list that isn't there at all. One without rows has a line that says so.
    pub const NONE: Room = Room { rows: 0, height: 0.0, low: 1, icons: false };
}

/// What the room of a list is remembered by. Pages show different rows of the same table.
pub fn room_key(hub: Hub, key: &str) -> String {
    format!("{} {key}", hub.slug())
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The room each list took when its page was last open, so it is kept while the list is read.
    pub lists: BTreeMap<String, Room>,
    /// Where it is kept. A window without this, as in a test, forgets it.
    #[serde(skip)]
    file: Option<PathBuf>,
    /// Whether that doesn't have the last of it.
    #[serde(skip)]
    changed: bool,
}

impl Memory {
    /// The room that a list of this page took.
    pub fn room(&self, hub: Hub, key: &str) -> Option<Room> {
        self.lists.get(&room_key(hub, key)).copied()
    }

    pub fn remember_lists(&mut self, lists: impl IntoIterator<Item = (String, Room)>) {
        for (key, room) in lists {
            self.changed |= self.lists.insert(key, room) != Some(room);
        }
    }
}

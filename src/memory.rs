//! How the window looked last. atmosd keeps it for the next one, which opens like it before anything is read. What the
//! machine or Atmos is set to is not here: that is read anew each time.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hub::Hub;
use crate::metrics::{Absence, Metric};

/// The room a list takes: its rows, and how high they are together, without the lines between them.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Room {
    pub rows: usize,
    pub height: f32,
    /// Which of its rows are one line high, a bit for each from the first. A long list shows fewer rows than
    /// there are bits.
    #[serde(default)]
    pub low: u32,
}

impl Room {
    /// Of a list that isn't there at all. One without rows has a line that says so.
    pub const NONE: Room = Room { rows: 0, height: 0.0, low: 1 };
}

/// What the room of a list is remembered by. Pages show different rows of the same table.
pub fn room_key(hub: Hub, key: &str) -> String {
    format!("{} {key}", hub.slug())
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The theme's colors.
    pub colors: Vec<(String, String)>,
    /// The desktop's text size.
    pub text_size: Option<f64>,
    /// How round the desktop's windows were.
    pub rounding: Option<f64>,
    /// The room each list took when its page was last open, so it is kept while the list is read.
    pub lists: BTreeMap<String, Room>,
    /// What this machine didn't have, by metric, and why.
    pub missing: BTreeMap<String, Absence>,
    /// Whether atmosd doesn't know of the last of it.
    #[serde(skip)]
    changed: bool,
}

impl Memory {
    /// What atmosd has kept. With nothing, or something that makes no sense, everything is unset.
    pub fn read(text: &str) -> Memory {
        serde_json::from_str(text).unwrap_or_default()
    }

    /// The text for atmosd, if there is something new in it.
    pub fn news(&self) -> Option<String> {
        self.changed.then(|| serde_json::to_string(self).ok()).flatten()
    }

    /// Notes that atmosd knows of it.
    pub fn told(&mut self) {
        self.changed = false;
    }

    /// Adds what an earlier window knew. Where this one knows better by now, that counts.
    pub fn recall(&mut self, had: Memory) {
        let now = std::mem::replace(self, had);
        if !now.colors.is_empty() {
            self.colors = now.colors;
        }
        self.text_size = now.text_size.or(self.text_size);
        self.rounding = now.rounding.or(self.rounding);
        self.lists.extend(now.lists);
        self.missing.extend(now.missing);
        self.changed = now.changed;
    }

    /// The room that a list of this page took.
    pub fn room(&self, hub: Hub, key: &str) -> Option<Room> {
        self.lists.get(&room_key(hub, key)).copied()
    }

    pub fn remember_colors(&mut self, colors: Vec<(String, String)>) {
        self.changed |= self.colors != colors;
        self.colors = colors;
    }

    pub fn remember_text_size(&mut self, size: f64) {
        self.changed |= self.text_size.replace(size) != Some(size);
    }

    pub fn remember_rounding(&mut self, px: f64) {
        self.changed |= self.rounding.replace(px) != Some(px);
    }

    /// Remembers which of these the machine doesn't have.
    pub fn remember_missing(&mut self, read: impl Iterator<Item = (Metric, Option<Absence>)>) {
        for (metric, missing) in read {
            let had = match &missing {
                Some(why) => self.missing.insert(metric.name().into(), why.clone()),
                None => self.missing.remove(metric.name()),
            };
            self.changed |= had != missing;
        }
    }

    pub fn remember_lists(&mut self, lists: impl IntoIterator<Item = (String, Room)>) {
        for (key, room) in lists {
            self.changed |= self.lists.insert(key, room) != Some(room);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_remembers_what_the_last_one_knew() {
        let room = |rows| Room { rows, height: 40.5, low: u32::MAX };
        let mut last = Memory::default();
        assert_eq!(last.news(), None);
        last.remember_text_size(14.0);
        last.remember_colors(vec![("accent".into(), "#ffffff".into())]);
        last.remember_lists([("a".into(), room(2)), ("b".into(), room(3))]);
        last.remember_missing([(Metric::BatteryCharge, Some(Absence::of("battery")))].into_iter());
        let kept = last.news().unwrap();
        last.told();
        last.remember_text_size(14.0);
        last.remember_missing(
            [(Metric::BatteryCharge, Some(Absence::of("battery"))), (Metric::CpuUsage, None)].into_iter(),
        );
        assert_eq!(last.news(), None, "nothing is new");
        assert_eq!(Memory::read(&kept), last);
        assert_eq!(Memory::read("of a later Atmos"), Memory::default());

        // It may come only once this window has seen something itself.
        let mut next = Memory::default();
        next.remember_text_size(9.0);
        next.remember_lists([("b".into(), room(5))]);
        next.recall(Memory::read(&kept));
        assert_eq!((next.text_size, next.colors.len(), next.missing.len()), (Some(9.0), 1, 1));
        assert_eq!((next.lists["a"], next.lists["b"]), (room(2), room(5)));
        assert!(next.news().is_some());
    }
}

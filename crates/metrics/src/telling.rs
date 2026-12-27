//! What rows and items tell the progress of, by the keys of the calls that they can make.

use super::view::{Button, Call, Entry, Item, Pick, Slide, Switch};

fn switched(switch: &Switch) -> impl Iterator<Item = &Call> {
    [&switch.turns, &switch.back].into_iter()
}

fn moved(slide: &Slide) -> impl Iterator<Item = &Call> {
    std::iter::once(&slide.does).chain(slide.mute.iter().flat_map(switched))
}

fn picked(pick: &Pick) -> impl Iterator<Item = &Call> {
    std::iter::once(&pick.does).chain(pick.other.values())
}

fn pressed(buttons: &[Button]) -> impl Iterator<Item = &Call> {
    buttons.iter().filter_map(|button| button.does.as_ref())
}

fn keys<'a>(calls: impl Iterator<Item = &'a Call>) -> impl Iterator<Item = &'a str> {
    calls.map(|call| call.key.as_str()).filter(|key| !key.is_empty())
}

impl Entry {
    /// What it is called where its row isn't seen.
    pub fn name(&self) -> String {
        // Devices and programs may tell no name. The buttons must still say what they are for.
        let title = if self.title.trim().is_empty() { "No name" } else { &self.title };
        if self.apart.is_empty() { title.into() } else { format!("{title}, {}", self.apart) }
    }

    /// The keys of all that a row says how it went.
    pub fn keys(&self) -> Vec<&str> {
        let calls = self.switch.iter().flat_map(switched);
        let calls = calls.chain(self.slide.iter().flat_map(moved)).chain(self.picks.iter().flat_map(picked));
        let calls = calls.chain(pressed(&self.buttons)).chain(pressed(&self.asides));
        let mut all: Vec<_> = keys(calls).chain(self.tells.iter().map(String::as_str)).collect();
        all.extend(self.stands_for.iter().flat_map(|other| other.keys()));
        all
    }
}

impl Item {
    /// The keys of all that it says how it went, without what the rows of a list do.
    pub fn keys(&self) -> Vec<&str> {
        let calls = self.switch.iter().flat_map(switched);
        let calls = calls.chain(self.slide.iter().flat_map(moved)).chain(self.pick.iter().flat_map(picked));
        keys(calls.chain(pressed(&self.buttons))).collect()
    }
}

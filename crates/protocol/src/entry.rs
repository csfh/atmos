//! What the row of an entry has in it.

use super::view::Entry;

impl Entry {
    /// Whether anything in its row takes the focus.
    pub fn is_pressable(&self) -> bool {
        let controls = self.switch.is_some() || self.slide.is_some() || !self.picks.is_empty();
        let buttons = !self.buttons.is_empty() || self.leads.is_some() || !self.copies.is_empty();
        controls || buttons || self.has_more()
    }

    /// Whether the menu of its row does more than its buttons, and has a button itself.
    pub fn has_more(&self) -> bool {
        self.moves.is_some() || !self.asides.is_empty()
    }

    /// Whether it says what is wrong, which is all there is to know.
    pub fn is_troubled(&self) -> bool {
        self.alert && self.value.is_empty()
    }

    /// The labels of its settings that stand in rows of their own under it. A single menu is beside its name.
    fn own_settings(&self) -> impl Iterator<Item = &str> {
        let picks = if self.picks.len() > 1 { &self.picks[..] } else { &[] };
        let slide = self.slide.iter().map(|slide| &*slide.label).filter(|label| !label.is_empty());
        picks.iter().map(|pick| &*pick.label).chain(slide)
    }

    /// How many those are.
    pub fn settings(&self) -> usize {
        self.own_settings().count()
    }

    /// Whether this is one of them.
    pub fn has_setting(&self, label: &str) -> bool {
        self.own_settings().any(|own| own == label)
    }
}

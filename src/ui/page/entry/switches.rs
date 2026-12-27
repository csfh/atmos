//! The switch of an entry.

use atmos_protocol::view::Switch;
use rune::tok::space;
use rune::{El, Side, row};

use super::Line;
use super::beside::AROUND;
use crate::state::{AppState, safe};
use crate::ui::kit::{TIP_DELAY, faint, switchable, tipped, toggle_switch};

/// What a switch or a menu is called where its row isn't seen.
pub(super) fn called(what: &str, name: &str) -> String {
    if what.is_empty() { name.into() } else { format!("{what}: {name}") }
}

impl Line<'_> {
    /// The switch, if it has one that can be flipped.
    pub(super) fn switch(&self) -> Option<&Switch> {
        self.entry.switch.as_ref().filter(|switch| switch.waits.is_empty())
    }

    /// Whether the row is the switch, as that of a setting is, for there is nothing else to press. Beside a button, a
    /// miss would switch something.
    pub(super) fn is_switch(&self) -> bool {
        let others = !self.entry.buttons.is_empty() || !self.entry.picks.is_empty() || self.entry.has_more();
        self.switch().is_some() && !others && !self.entry.is_troubled()
    }

    /// Has an element flip the switch.
    pub(super) fn flips(&self, e: El, key: &str) -> El {
        let Some(switch) = self.switch() else { return e };
        let (on, _) = self.u.s.feed.flipped(switch);
        let (own, flips) = (key.to_string(), switch.clone());
        let flip = move |s: &mut AppState| {
            s.note_focus(Some(&own));
            s.flip(&flips);
        };
        switchable(e, self.u.p, &called(&switch.label, &self.name), on, flip).description(self.about.clone())
    }

    pub(super) fn toggle(&self) -> Option<El> {
        let switch = self.switch()?;
        let key = safe(&format!("{} switch", self.key));
        // As it was flipped, and not only once that is done.
        let holder = self.holder(&key, self.u.s.feed.flipped(switch).0);
        let shown = if self.is_switch() { holder } else { self.u.served(&key, self.flips(holder, &key)) };
        // One without a name of its own is called as its row.
        Some(match &*switch.label {
            "" => shown,
            what => tipped(self.u, shown, &key, what, (Side::Top, TIP_DELAY)),
        })
    }

    /// A switch that can't be used before something else was done.
    pub(super) fn locked(&self) -> Option<El> {
        let Switch { label, waits: first, .. } =
            self.entry.switch.as_ref().filter(|switch| !switch.waits.is_empty())?;
        let holder = self.holder(&safe(&format!("{} switch", self.key)), false);
        let holder = holder.role("switch").checked(false).disabled(true);
        let holder = holder.label(called(label, &self.name)).description(first.as_str());
        // It is faint already while everything is.
        let switch = if self.u.s.alone() { holder } else { faint(holder) };
        // What is disabled doesn't hear the pointer.
        let around = safe(&format!("{} locked", self.key));
        Some(tipped(self.u, row().key(around.clone()).child(switch), &around, first, (Side::Top, TIP_DELAY)))
    }

    /// The place of a switch, with room to press around it.
    fn holder(&self, key: &str, on: bool) -> El {
        let holder = row().key(key.to_string()).padding(AROUND).radius(space::S3 + 2.0);
        // The switch lines up with those of other rows, not the room to press around it.
        self.u.fades(holder.mr(-AROUND).child(toggle_switch(self.u.p, key, on)))
    }
}

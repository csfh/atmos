//! The menus of an entry.

use atmos_protocol::view::{Pick, Place};
use rune::El;

use super::Line;
use super::beside::SWITCH_ROOM;
use super::switches::called;
use crate::state::safe;
use crate::ui::kit::picker;

impl Line<'_> {
    /// Adds the only menu that it has. One fits beside the name, and more get a line each.
    pub(super) fn picked(&self, control: El) -> El {
        let [only] = &self.entry.picks[..] else { return control };
        // In a very narrow row it gives way before the switch after it leaves the card, by as much as the others.
        // Settings of a device aren't compared with each other, so each stands at the end of its row.
        let switches = self.beside.switches && !self.entry.explains;
        let room = self.u.left_beside(if switches { SWITCH_ROOM } else { 0.0 });
        let control = control.child(self.pick(only).w(self.u.control_width().min(room)).shrink().min_w(0.0));
        if switches && self.entry.switch.is_none() {
            // Where others have their switch, so that the menus of the list line up.
            return control.mr(SWITCH_ROOM);
        }
        control
    }

    pub(super) fn pick(&self, pick: &Pick) -> El {
        // Every row of the list has one of this name.
        let label = called(&pick.label, &self.name);
        let own = if pick.label.is_empty() { self.key.clone() } else { format!("{} {}", self.key, pick.label) };
        let of = Place { key: self.list.into(), entry: self.entry.key.clone(), ..Place::default() };
        let picker = picker(self.u, &own, &label, pick, &of).description(self.about.clone());
        self.u.needs_service(&safe(&format!("{own}-trigger")), picker)
    }
}

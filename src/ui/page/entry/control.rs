//! What stands beside the name of an entry, in one line.

use atmos_metrics::view::Meter;
use rune::tok::space;
use rune::{El, el, row};

use super::Line;
use super::beside::{MORE_EDGE, SWITCH_ROOM};
use crate::state::{AppState, Offering, safe};
use crate::ui::kit::{
    CONTROL, COPY_EDGE, Pressed, Weight, button, copy_button, meter, more_button, shortcuts,
};
use crate::ui::page::buttons::{SHOW, more_key, press, show_key};

impl Line<'_> {
    pub(super) fn control(&self, offers: &[Offering]) -> El {
        let (entry, beside) = (self.entry, self.beside);
        let mut control = row().key("control").gap(space::S2).center_y().shrink().min_w(0.0);
        if self.switch().is_none() {
            // As its value does. A switch slides, though, and what is beside one hardly ever changes.
            control = control.instant_changes();
        }
        control = control.children(self.value()).children(self.amount());
        // After the value, whose length differs, so that the bars of a list line up.
        if let Some((level, width)) = entry.level.zip(self.u.level_width(beside.after())) {
            let of = Meter { label: self.name.clone(), level, ..Meter::default() };
            control = control.child(row().key("level-box").w(width).child(meter(self.u, &of)));
        }
        if !entry.keys.is_empty() {
            control = control.child(shortcuts(self.u.p, &entry.keys, beside.typed));
        }
        control = self.ends(control.children(self.buttons()), offers);
        if !entry.copies.is_empty() {
            control = control.child(self.copy()).mr(COPY_EDGE);
        }
        self.picked(control).children(self.locked()).children(self.toggle())
    }

    fn buttons(&self) -> Vec<El> {
        let own = self.entry.buttons.iter().enumerate();
        let own = own.map(|(i, b)| press(self.u, &format!("{} button {i}", self.key), &self.name, b, Weight::Quiet));
        let show = self.entry.leads.clone().map(|to| {
            let own = show_key(&self.key);
            let button = button(self.u.p, &own, SHOW, Weight::Quiet, true).label(format!("{SHOW}: {}", self.name));
            button.pressed(move |s: &mut AppState| s.lead(&to, &own))
        });
        own.chain(show).map(|button| button.description(self.about.clone())).collect()
    }

    /// Adds the button for its menu, or the room of that, and has the row end where the others do.
    fn ends(&self, mut control: El, offers: &[Offering]) -> El {
        let (entry, beside) = (self.entry, self.beside);
        let pressed = !entry.buttons.is_empty() || entry.leads.is_some();
        // Bars and buttons line up with those that have one after them.
        let keeps_room = beside.more && (entry.level.is_some() || pressed && !beside.both);
        if entry.has_more() {
            let (row, own) = (safe(&self.key), more_key(&self.key));
            control = control.child(more_button(self.u, &row, &own, &self.name, offers.to_vec()));
        } else if keeps_room {
            control = control.child(el().key("no-more").w(CONTROL).a11y_hidden());
        }
        let edge = match entry.has_more() || keeps_room {
            true => Some(MORE_EDGE),
            false => pressed.then(|| -self.u.p.quiet_reach()),
        };
        // Below what stands over the switches it would seem to be about that.
        let under_switches = beside.both && entry.buttons.is_empty() && self.switch().is_none();
        match edge.filter(|_| entry.picks.is_empty() && self.switch().is_none()) {
            _ if under_switches => control.mr(SWITCH_ROOM),
            // The word or the dots end where the values and buttons of other rows do, not the room around them.
            Some(edge) => control.mr(if beside.both { SWITCH_ROOM } else { edge }),
            None => control,
        }
    }

    fn copy(&self) -> El {
        let (name, hides) = (&self.name, self.entry.hidden);
        let after = if hides { format!("{name} copied for 1 minute") } else { format!("{name} copied") };
        // Not told its value, which may be thousands of letters.
        let named = [&*format!("Copy: {name}"), &*after];
        copy_button(self.u, &safe(&self.key), named, "", (&self.entry.copies, hides))
    }
}

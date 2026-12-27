//! What stands beside the name of an entry: values, buttons, a picker and a switch.

use rune::tok::space;
use rune::{El, Side, el, row};

use super::{Line, Switch, called};
use crate::metrics::Offered;
use crate::pages::Pick;
use crate::state::{AppState, Offering, safe};
use crate::theme::type_;
use crate::ui::kit::{
    self, CONTROL, COPY_EDGE, Pressed, TIP_DELAY, Weight, button, copy_button, faint, marked, meter, picker, shortcuts,
    tipped, toggle_switch, value_box, value_within,
};
use crate::ui::page::beside::{AMOUNT, AROUND, Beside, MORE_EDGE, SWITCH_ROOM, VALUE_ROOM};
use crate::ui::page::buttons::{SHOW, more_key, press, shows};

impl Line<'_> {
    /// All of it, in one line. With `whole` it is the row that switches.
    pub(super) fn control(&self, offers: &[Offering], switch: Option<&Switch>, whole: bool) -> El {
        let (entry, beside) = (self.entry, self.beside);
        let mut control = row().key("control").gap(space::S2).center_y().shrink().min_w(0.0);
        if entry.switch.is_none() {
            // As its value does. A switch slides, though, and what is beside one hardly ever changes.
            control = control.instant_changes();
        }
        control = control.children(self.value()).children(self.amount());
        // After the value, whose length differs, so that the bars of a list line up.
        if let Some((level, width)) = entry.level.zip(self.u.level_width(beside.after())) {
            control = control.child(row().key("level-box").w(width).child(meter(self.u.p, &self.name, level)));
        }
        if !entry.keys.is_empty() {
            control = control.child(shortcuts(self.u.p, &entry.keys, beside.typed));
        }
        control = control.children(self.buttons());
        control = self.ends(control, offers);
        if !entry.copies.is_empty() {
            control = control.child(self.copy()).mr(COPY_EDGE);
        }
        // One picker fits beside the name. More get a line each.
        if let [only] = &entry.picks[..] {
            // In a very narrow row it gives way before the switch after it leaves the card, by as much as the others.
            // Settings of a device aren't compared with each other, so each stands at the end of its row.
            let switches = beside.switches && !entry.explains;
            let room = self.u.left_beside(if switches { SWITCH_ROOM } else { 0.0 });
            control = control.child(self.pick(only).w(self.u.control_width().min(room)).shrink().min_w(0.0));
            if switches && entry.switch.is_none() && entry.locked.is_none() {
                // Where others have their switch, so that the pickers of the list line up.
                control = control.mr(SWITCH_ROOM);
            }
        }
        control.children(self.locked()).children(switch.map(|switch| self.toggle(switch, whole)))
    }

    /// Says what stands over the values of a list, for whoever hears a row and not what is over it.
    fn told(words: El, column: Option<&str>, value: &str) -> El {
        // "1 crash" and "2 crashes" say what they are, below "Crashes".
        let counts = |column: &str| {
            let last = value.rsplit(' ').next().unwrap_or_default();
            !last.is_empty() && column.to_lowercase().starts_with(last)
        };
        match column.filter(|column| !counts(column)) {
            Some(column) => words.label(format!("{column}: {value}")),
            None => words,
        }
    }

    fn value(&self) -> Option<El> {
        let (u, entry, beside) = (self.u, self.entry, self.beside);
        if entry.value.is_empty() {
            return None;
        }
        let shown = beside.value_of(u, entry);
        let color = if entry.alert { u.p.danger } else { u.p.t.text_secondary };
        let words = (&*entry.value, &*shown, &*entry.exact);
        let value = value_within(u, &safe(&self.key), words, !entry.versioned, entry.newer, beside.typed).color(color);
        let value = Self::told(value, beside.names[0], &entry.value);
        let room = VALUE_ROOM - if entry.amount.is_some() { AMOUNT + space::S2 } else { 0.0 };
        let after = match entry.exact.is_empty() && !beside.both {
            false => beside.room_after(entry),
            // Further from a button than buttons are from each other, as in lists that are compared.
            true if entry.amount.is_none() && entry.level.is_none() && Beside::buttons_of(entry) > 0.0 => space::S2,
            true => 0.0,
        };
        Some(value_box(value).max_w(room).mr(after))
    }

    fn amount(&self) -> Option<El> {
        let amount = self.entry.amount.as_ref()?;
        let words = marked(self.u.p, amount, self.beside.typed, 1).key("words").font(type_::VALUE);
        let words = Self::told(words.color(self.u.p.t.text_secondary), self.beside.names[1], amount);
        let place = row().key("amount-box").w(AMOUNT).justify_end().children((!amount.is_empty()).then_some(words));
        Some(place.mr(self.beside.room_after(self.entry)))
    }

    fn buttons(&self) -> Vec<El> {
        let own = self.entry.buttons.iter().enumerate();
        let own = own.map(|(i, b)| press(self.u, &format!("{} button {i}", self.key), &self.name, b, Weight::Quiet));
        let show = self.entry.leads.clone().map(|(home, sought)| {
            let own = safe(&format!("{} show", self.key));
            let show = button(self.u.p, &own, SHOW, Weight::Quiet, true).label(format!("Show: {}", self.name));
            show.pressed(shows(own, home, sought))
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
            control = control.child(kit::more_button(self.u, &row, &own, &self.name, offers.to_vec()));
        } else if keeps_room {
            control = control.child(el().key("no-more").w(CONTROL).a11y_hidden());
        }
        let edge = match entry.has_more() || keeps_room {
            true => Some(MORE_EDGE),
            false => pressed.then(|| -self.u.p.quiet_reach()),
        };
        // Below what stands over the switches it would seem to be about that.
        let under_switches = beside.both && entry.buttons.is_empty() && entry.switch.is_none();
        match edge.filter(|_| entry.picks.is_empty() && entry.switch.is_none()) {
            _ if under_switches => control.mr(SWITCH_ROOM),
            // The word or the dots end where the values and buttons of other rows do, not the room around them.
            Some(edge) => control.mr(if beside.both { SWITCH_ROOM } else { edge }),
            None => control,
        }
    }

    fn copy(&self) -> El {
        let (name, hides) = (&self.name, self.entry.hides());
        let after = if hides { format!("{name} copied for 1 minute") } else { format!("{name} copied") };
        // Not told its value, which may be thousands of letters.
        let named = [&*format!("Copy: {name}"), &*after];
        copy_button(self.u, &safe(&self.key), named, "", (&self.entry.copies, hides))
    }

    /// A picker as it was chosen, and not only once that is done.
    pub(super) fn pick(&self, pick: &Pick) -> El {
        let mut chosen = pick.clone();
        let choice = |option: &Offered| (pick.choose)(&option.value);
        if let Some(asked) = pick.options.first().and_then(|any| self.u.s.metrics.asked(&choice(any)))
            && let Some(option) = pick.options.iter().find(|option| choice(option) == *asked)
        {
            chosen.now.clone_from(&option.value);
        }
        let now = chosen.now.clone();
        let run = move |s: &mut AppState, value: &str| {
            if value != chosen.now {
                s.run(&(chosen.choose)(value));
            }
        };
        // Every row of the list has one of this name.
        let label = called(pick.label, &self.name);
        let own = if pick.label.is_empty() { self.key.clone() } else { format!("{} {}", self.key, pick.label) };
        let picker = picker(self.u, &own, &label, &pick.options, &now, run);
        self.u.needs_service(&safe(&format!("{own}-trigger")), picker.description(self.about.clone()))
    }

    /// The place of a switch, with room to press around it.
    fn holder(&self, key: &str, on: bool) -> El {
        let holder = row().key(key.to_string()).padding(AROUND).radius(14.0);
        // The switch lines up with those of other rows, not the room to press around it.
        self.u.fades(holder.mr(-AROUND).child(toggle_switch(self.u.p, key, on)))
    }

    fn toggle(&self, switch: &Switch, whole: bool) -> El {
        let key = safe(&format!("{} switch", self.key));
        let holder = self.holder(&key, switch.on);
        let shown = if whole { holder } else { self.u.served(&key, self.flips(holder, &key, switch)) };
        // One without a name of its own is called as its row.
        match switch.what {
            "" => shown,
            what => tipped(self.u, shown, &key, what, (Side::Top, TIP_DELAY)),
        }
    }

    /// A switch that can't be used before something else was done.
    fn locked(&self) -> Option<El> {
        let (what, first) = self.entry.locked?;
        let switch = self.holder(&safe(&format!("{} switch", self.key)), false);
        let switch = if self.u.s.alone() { switch } else { faint(switch) };
        let switch = switch.role("switch").checked(false).disabled(true);
        let switch = switch.label(format!("{what}: {}", self.name)).description(first);
        // What is disabled doesn't hear the pointer.
        let around = safe(&format!("{} locked", self.key));
        Some(tipped(self.u, row().key(around.clone()).child(switch), &around, first, (Side::Top, TIP_DELAY)))
    }
}

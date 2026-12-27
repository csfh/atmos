//! How the controls beside the names in a list line up.

use std::borrow::Cow;

use rune::tok::space;

use super::buttons::SHOW;
use crate::pages::{self, Entry};
use crate::theme::{Paint, type_};
use crate::ui::kit::{self, CONTROL, COPY_EDGE, ICON, ICON_GAP, NAME, SWITCH, Ui, path_within};

/// What the rows of a list keep room for, so that they line up, because others of it have it.
#[derive(Clone, Copy, Default)]
pub(super) struct Beside<'a> {
    pub(super) switches: bool,
    /// Whether some have buttons before their switch.
    pub(super) both: bool,
    /// How wide the buttons are, if there are numbers, times or states before them to compare, with
    /// what keeps the first further from these than from the next button.
    pub(super) buttons: f32,
    /// Whether any of them has an amount after its value.
    pub(super) amounts: bool,
    /// Whether any of them has a button for its menu.
    pub(super) more: bool,
    /// How far the last button of a row goes beyond the edge: see `Paint::quiet_reach`.
    pub(super) reach: f32,
    /// What was typed into the search that looks through the list, whose words are marked in the rows.
    pub(super) typed: &'a str,
    /// What stands over the values and the amounts, for whoever hears a row and not what is over it.
    pub(super) names: [Option<&'static str>; 2],
}

impl Beside<'_> {
    pub(super) fn of(p: Paint, all: &[Entry]) -> Self {
        let both = all.iter().any(|entry| entry.switch.is_some() && !entry.buttons.is_empty());
        let compared = both || all.iter().any(|entry| entry.amount.is_some() || !entry.exact.is_empty());
        let buttons = all.iter().filter(|_| compared).map(Beside::buttons_of).fold(0.0, f32::max);
        let buttons = if buttons > 0.0 { buttons + space::S2 } else { 0.0 };
        let switches = all.iter().any(|entry| entry.switch.is_some());
        let amounts = all.iter().any(|entry| entry.amount.is_some());
        let more = all.iter().any(Entry::has_more);
        Beside { switches, both, buttons, amounts, more, reach: p.quiet_reach(), typed: "", names: [None, None] }
    }

    /// How wide the buttons of a row are, with the gap before each.
    pub(super) fn buttons_of(entry: &Entry) -> f32 {
        let wide = |label: &str| rune::text::advance(label, type_::LABEL).ceil() + 3.0 * space::S2;
        let leads = entry.leads.as_ref().map_or(0.0, |_| wide(SHOW));
        let more = if entry.has_more() { MORE_ROOM } else { 0.0 };
        entry.buttons.iter().map(|b| wide(&b.label)).sum::<f32>() + leads + more
    }

    /// What the bars of a list have after them.
    pub(super) fn after(&self) -> f32 {
        if self.more { MORE_ROOM + MORE_EDGE } else { 0.0 }
    }

    /// How wide everything is that stands after the name of a row without a picker, bar or keys, with this much
    /// of its value.
    pub(super) fn taken_by(&self, entry: &Entry, said: &str) -> f32 {
        let wide = |words: &str| kit::value_width(words, !entry.versioned);
        let value = match &entry.amount {
            // Its share changes all the time, and what is under its name isn't to change with that.
            Some(_) if said.ends_with('%') => wide(said).max(wide("100.0%")) + 2.0 * space::S2 + AMOUNT,
            Some(_) => wide(said) + 2.0 * space::S2 + AMOUNT,
            None if said.is_empty() => 0.0,
            None => wide(said).min(VALUE_ROOM) + space::S2,
        };
        let own = Beside::buttons_of(entry);
        // Only values and amounts line up before them.
        let compared = self.buttons > 0.0 && value > 0.0;
        let buttons = match own {
            _ if compared => self.buttons,
            0.0 => 0.0,
            // A value is further from them than they are from each other. Those without one for a menu may keep its room.
            _ => {
                own + if said.is_empty() { 0.0 } else { space::S2 }
                    + if self.more && !entry.has_more() { MORE_ROOM } else { 0.0 }
            }
        };
        let switch = self.both || entry.switch.is_some() || entry.locked.is_some();
        let copy = if entry.copies.is_empty() { 0.0 } else { MORE_ROOM };
        // The last of them goes beyond the edge, and what has a switch after it doesn't.
        let beyond = match () {
            () if !entry.copies.is_empty() => -COPY_EDGE,
            () if switch => 0.0,
            () if own > 0.0 && self.more => -MORE_EDGE,
            () if own > 0.0 || compared => self.reach,
            () => 0.0,
        };
        // Each comes with the gap before it, and the first has none.
        (value + buttons + copy + if switch { SWITCH_ROOM } else { 0.0 } - space::S2 - beyond).max(0.0)
    }

    /// As much of the value of a row as there is room for beside its name and what stands after it: see
    /// [`path_within`]. What is typed into the search and is in there has to be seen.
    pub(super) fn value_of<'e>(&self, u: &Ui, entry: &'e Entry) -> Cow<'e, str> {
        let value = entry.value.as_str();
        if entry.versioned || !entry.picks.is_empty() || !pages::marks(value, self.typed, 1).is_empty() {
            return value.into();
        }
        let wide = |words: &str, font| rune::text::advance(words, font).ceil() + 1.0;
        let under = if *entry.copies == *entry.detail { type_::CODE } else { type_::HINT };
        let name = wide(&entry.title, type_::STRONG).max(wide(&entry.detail, under)).min(NAME);
        let mark = entry.mark.as_ref().map_or(0.0, |_| ICON + ICON_GAP);
        let others = mark + self.taken_by(entry, value) - kit::value_width(value, true).min(VALUE_ROOM);
        path_within(value, (u.name_beside(others) - name).min(VALUE_ROOM), type_::CODE)
    }

    /// What a row with fewer buttons leaves free after its number, time or state.
    pub(super) fn room_after(&self, entry: &Entry) -> f32 {
        let own = Beside::buttons_of(entry);
        // The room around the last word goes beyond the edge, but not into that of the switches.
        let last = if own > 0.0 || self.both { 0.0 } else { self.reach };
        (self.buttons - own - last).max(0.0)
    }
}

/// What the button for the menu of a row takes with the gap before it, and how far it goes beyond the edge for its
/// dots to end there.
const MORE_ROOM: f32 = CONTROL + space::S2;
pub(super) const MORE_EDGE: f32 = -6.0;

/// The room to press around a switch.
pub(super) const AROUND: f32 = 3.0;

/// What a switch takes with the gap before it.
pub(super) const SWITCH_ROOM: f32 = space::S2 + AROUND + SWITCH.0;

/// What the value of a row may take at most.
pub(super) const VALUE_ROOM: f32 = 260.0;

/// As wide as an amount gets: `999 MB`, `99.9 GB`.
pub(super) const AMOUNT: f32 = 58.0;

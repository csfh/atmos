//! The rows of a list, as data.

mod controls;
mod detail;
mod finding;
mod mark;

use std::cell::OnceCell;

pub use controls::{Button, Does, Pick, Slide};
pub use detail::Detail;
pub use finding::{gathered, sought, sought_in, tell_apart};
pub use mark::{Mark, Strength, marked};

use super::places::Found;
use super::search::nearly;
use crate::metrics::{Action, Call};
use detail::ARROW;

/// One row of a list, whatever the list is of.
#[derive(Clone, Default)]
pub struct Entry {
    /// What tells it apart in its list.
    pub key: String,
    pub title: String,
    /// What else its controls are called by, where others of its list have the same title.
    pub apart: String,
    pub detail: Detail,
    /// The detail begins with a folder, of which the end says the most.
    pub placed: bool,
    /// The detail is a sentence, like the hint of a setting, and all of it is to be read.
    pub explains: bool,
    /// The part of the detail that is a command, to set it apart.
    pub code: String,
    pub value: String,
    /// Whether the value is a version. Some look like an address: `7.1.2.36`.
    pub versioned: bool,
    /// Where in the value begins what is new about it, if it is an update.
    pub newer: Option<usize>,
    /// How much room or memory it takes, in a column of its own after the value. Empty if only this
    /// one doesn't say.
    pub amount: Option<String>,
    /// Shortcuts that do it, any one of them, each written like "Super + Shift + Q".
    pub keys: Vec<String>,
    pub mark: Option<Mark>,
    /// All of what the value says in short, for whoever points at it.
    pub exact: String,
    /// What it goes by in the other order of its list.
    pub weight: f64,
    /// The detail or value is a problem.
    pub alert: bool,
    /// How full something is, from 0 to 1.
    pub level: Option<f64>,
    /// A switch: what it is for, whether it is on, and what flips it.
    pub switch: Option<(&'static str, bool, Call)>,
    /// What asks before the switch is flipped one way, where that does more than anybody would think.
    pub asks: Option<Button>,
    /// A switch that can't be flipped yet: what it is for, and what has to be done first.
    pub locked: Option<(&'static str, &'static str)>,
    pub picks: Vec<Pick>,
    pub slide: Option<Slide>,
    pub buttons: Vec<Button>,
    /// What only the menu of its row offers.
    pub asides: Vec<Button>,
    /// It is an app that can be added to the dock, or removed from it, in the menu of its row.
    pub docks: bool,
    /// It can be moved among those of its list that can be, too.
    pub moves: bool,
    /// What is of use elsewhere, and has a button that copies it: its detail, or what that only tells of. Empty
    /// when there is nothing.
    pub copies: String,
    /// Where to look at it or do something about it, and what to search for there.
    pub leads: Option<(Found, String)>,
    /// More that it says the outcome of, by what is done to it: a button may be gone by the time that what
    /// it did has failed.
    pub tells: Option<(Call, &'static [Action])>,
    pub series: Series,
    /// The heading above it, where it is the first of a group. Who searches doesn't need any.
    pub heading: Option<Box<Entry>>,
    /// It is such a heading itself.
    pub heads: bool,
    /// Everything it is searched by, in lower case, once it has been. Lists that stay from one
    /// frame to the next are searched in each of them.
    pub(super) sought: OnceCell<String>,
}

/// Whether it is one of several that only differ by a number, such as those for each workspace. Until somebody
/// searches for one of them, a single row says it for all.
#[derive(Clone, Default)]
pub enum Series {
    #[default]
    None,
    /// The first of them, with the row that is there for all.
    First(Box<Entry>),
    Later,
}

/// In place of a value that others who see the window shouldn't.
pub(super) const HIDDEN: &str = "Hidden, may be a password or key";

impl Entry {
    /// Whether its row has anything that takes the focus.
    pub fn pressable(&self) -> bool {
        let others = self.switch.is_some() || !self.picks.is_empty() || self.leads.is_some() || self.slide.is_some();
        others || !self.buttons.is_empty() || !self.copies.is_empty() || self.has_more()
    }

    /// Whether the menu of its row does more than its buttons, and has a button itself.
    pub fn has_more(&self) -> bool {
        self.docks || self.moves || !self.asides.is_empty()
    }

    /// Whether its value may be a password or key, which isn't shown.
    pub fn hides(&self) -> bool {
        &*self.detail == HIDDEN
    }

    /// What is copied from the menu of its row besides its name, and what that is called there.
    pub fn copied(&self) -> (&'static str, &str) {
        // It may have something before it, such as when that crashed.
        let path = self.detail.parts().next_back().filter(|last| last.starts_with('/') || last.starts_with("~/"));
        match &*self.detail {
            // What its own button copies, which may not be shown.
            HIDDEN if !self.copies.is_empty() => ("Copy value for 1 minute", &self.copies),
            _ if !self.copies.is_empty() => ("Copy value", &self.copies),
            HIDDEN => ("", ""),
            detail if !self.code.is_empty() && detail.ends_with(&self.code) => ("Copy command", &self.code),
            detail => match path {
                Some(path) => ("Copy path", path),
                None => ("Copy details", detail),
            },
        }
    }

    /// How many settings stand in rows of their own under it. A single picker is beside its name.
    pub fn settings(&self) -> usize {
        let picks = if self.picks.len() > 1 { self.picks.len() } else { 0 };
        picks + usize::from(self.slide.as_ref().is_some_and(|slide| !slide.label.is_empty()))
    }

    pub(super) fn new(key: impl Into<String>, title: impl Into<String>) -> Entry {
        Entry { key: key.into(), title: title.into(), ..Entry::default() }
    }

    pub(super) fn version(self, version: impl Into<String>) -> Entry {
        Entry { versioned: true, ..self.value(version) }
    }

    /// From what version to what other one it can go.
    pub(super) fn update(self, was: &str, now: &str) -> Entry {
        let newer = new_from(was, now).map(|from| was.len() + ARROW.len() + from);
        Entry { newer, ..self.version(&*Detail::change(was, now)) }
    }

    pub(super) fn detail(mut self, detail: impl Into<Detail>) -> Entry {
        self.detail = detail.into();
        self
    }

    /// What something says about itself, unless that is only its name once more.
    pub(super) fn about(self, about: impl Into<Detail>) -> Entry {
        let about = about.into();
        let repeats = about.trim().to_lowercase() == self.title.to_lowercase();
        self.detail(if repeats { Detail::default() } else { about })
    }

    /// What it says and the command it runs, which is there where there is room for both.
    pub(super) fn runs(self, says: &str, command: String) -> Entry {
        let mut entry = self.about(command).command();
        entry.detail = Detail::from(says).and(&entry.code);
        entry
    }

    /// A detail that is nothing but a command.
    pub(super) fn command(mut self) -> Entry {
        self.code = self.detail.to_string();
        self
    }

    pub(super) fn value(mut self, value: impl Into<String>) -> Entry {
        self.value = value.into();
        self
    }

    pub(super) fn amount(mut self, amount: impl Into<String>) -> Entry {
        self.amount = Some(amount.into());
        self
    }

    pub(super) fn weight(mut self, weight: f64) -> Entry {
        self.weight = weight;
        self
    }

    pub(super) fn mark(mut self, mark: Mark) -> Entry {
        self.mark = Some(mark);
        self
    }

    pub(super) fn keys(mut self, keys: impl Into<String>) -> Entry {
        self.keys.push(keys.into());
        self
    }

    pub(super) fn alert(mut self, alert: bool) -> Entry {
        self.alert = alert;
        self
    }

    pub(super) fn switch(mut self, what: &'static str, on: bool, flip: Call) -> Entry {
        self.switch = Some((what, on, flip));
        self
    }

    pub(super) fn asks(mut self, first: Option<Button>) -> Entry {
        self.asks = first;
        self
    }

    /// What it is of, where others of its list have the same title.
    pub(super) fn apart(mut self, of: impl Into<String>) -> Entry {
        self.apart = of.into();
        self
    }

    /// What it does, as the hint of a setting tells it.
    pub(super) fn explained(self, how: impl Into<Detail>) -> Entry {
        Entry { explains: true, ..self.detail(how) }
    }

    pub(super) fn locked(mut self, what: &'static str, first: &'static str) -> Entry {
        self.locked = Some((what, first));
        self
    }

    pub(super) fn button(mut self, button: Button) -> Entry {
        self.buttons.push(button);
        self
    }

    /// What is done with a row less often, or takes something away, is in its menu.
    pub(super) fn aside(mut self, button: Button) -> Entry {
        self.asides.push(button);
        self
    }

    pub(super) fn pick(mut self, pick: Pick) -> Entry {
        self.picks.push(pick);
        self
    }

    /// What it is called where its row isn't seen.
    pub fn name(&self) -> String {
        // Devices and programs may tell no name. The buttons must still say what they are for.
        let title = if self.title.trim().is_empty() { "No name" } else { self.title.as_str() };
        if self.apart.is_empty() { title.into() } else { format!("{title}, {}", self.apart) }
    }

    /// Whether it has every word of a lower-case query.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty() || query.split_whitespace().all(|word| self.sought().contains(word))
    }

    /// The same, but for a typo in some of them.
    pub fn nearly_matches(&self, query: &str) -> bool {
        nearly(self.sought(), query)
    }

    pub(super) fn sought(&self) -> &str {
        self.sought.get_or_init(|| {
            let keys = self.keys.join(" ");
            // "Super + Q" is typed "super+q" too.
            let close = keys.replace(" + ", "+");
            let amount = self.amount.as_deref().unwrap_or_default();
            let said = [&*self.title, &*self.detail, &*self.value, amount, &*self.exact, &*keys, &*close];
            said.join(" ").to_lowercase()
        })
    }

    /// Where the progress of everything it can do is found.
    pub fn work_keys(&self) -> impl Iterator<Item = String> {
        let switch = self.switch.iter().map(|(_, _, call)| call.key());
        // Some options have an action of their own.
        let picks = self.picks.iter().flat_map(|pick| {
            let mut keys: Vec<_> = pick.options.iter().map(|option| (pick.choose)(&option.value).key()).collect();
            keys.dedup();
            keys
        });
        let mute = self.slide.iter().filter_map(|slide| slide.mute.as_ref()).map(|(_, call)| call.key());
        let slide = self.slide.iter().map(|slide| slide.lever.call(0.0).key()).chain(mute);
        let told = self
            .tells
            .iter()
            .flat_map(|(call, all)| all.iter().map(|&action| Call { action, args: call.args.clone() }.key()));
        told.chain(switch).chain(picks).chain(slide).chain(self.buttons.iter().chain(&self.asides).map(Button::key))
    }
}

/// Where in the new one of two versions it is no longer as the old one: `1.14.0` and `1.15.1` at its `15.1`. Numbers
/// are compared as a whole. None if nothing is new.
fn new_from(was: &str, now: &str) -> Option<usize> {
    let same: usize = was.chars().zip(now.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let ends = |rest: &str| !rest.starts_with(char::is_alphanumeric);
    if ends(&was[same..]) && ends(&now[same..]) {
        return Some(same + now[same..].find(char::is_alphanumeric)?);
    }
    Some(now[..same].rfind(|c: char| !c.is_alphanumeric()).map_or(0, |at| at + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_new_about_a_version_is_known() {
        for (was, now, new) in [
            ("3.35.11", "3.36.4", "36.4"),
            ("7.3.10-4", "7.3.10-6", "6"),
            ("1.1.4", "1.1.8", "8"),
            ("1.9", "1.10", "10"),
            ("1.1", "1.10", "10"),
            ("1.1", "1.1.2", "2"),
            ("5.0-1", "1:5.0-1", "1:5.0-1"),
            ("2026.12.14", "2027.01.02", "2027.01.02"),
            ("r12.ab3f", "r13.c01d", "r13.c01d"),
            ("1.0+é1", "1.0+é2", "é2"),
        ] {
            let entry = Entry::new("a", "a").update(was, now);
            assert_eq!(entry.value, format!("{was} → {now}"));
            assert_eq!(entry.newer.map(|from| &entry.value[from..]), Some(new), "{was} {now}");
        }
        for (was, now) in [("1.1", "1.1"), ("1.1.2", "1.1")] {
            assert_eq!(new_from(was, now), None, "{was} {now}");
        }
    }
}

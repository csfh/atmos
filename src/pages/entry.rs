//! The rows of a list, as data.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::chords::{Chord, only_keys};
use super::lists::joined;
use super::places::Found;
use super::search::{nearly, resembles};
use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, Offered, Value};
use crate::state::{Asks, Field, Lever};

/// One row of a list, whatever the list is of.
#[derive(Clone, Default)]
pub struct Entry {
    /// What tells it apart in its list.
    pub key: String,
    pub title: String,
    /// What else its controls are called by, where others of its list have the same title.
    pub apart: String,
    pub detail: String,
    /// The detail begins with a folder, of which the end says the most.
    pub placed: bool,
    /// The part of the detail that is a command, to set it apart.
    pub code: String,
    pub value: String,
    /// Whether the value is a version. Some look like an address: `7.1.2.36`.
    pub versioned: bool,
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

/// What an entry is known by before its name is read.
#[derive(Clone, PartialEq, Debug)]
pub enum Mark {
    /// An app, by the file with its icon, or nothing if it has none.
    App(String),
    /// A device, by the word that atmosd has for its kind, or nothing if it doesn't say.
    Device(String),
    /// A Wi-Fi network, by how strong it is.
    Wifi(Strength),
    /// Something of a page.
    Page(Hub),
    /// A program that others can reach, over the network or only on this machine.
    Reach { open: bool },
}

/// How well a Wi-Fi network is heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Strength {
    Weak,
    Fair,
    Strong,
}

impl Strength {
    pub fn of(percent: f64) -> Strength {
        match percent {
            p if p >= 70.0 => Strength::Strong,
            p if p >= 40.0 => Strength::Fair,
            _ => Strength::Weak,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Strength::Weak => "Weak",
            Strength::Fair => "Fair",
            Strength::Strong => "Strong",
        }
    }
}

/// Whether the entries of a table have marks.
pub fn marked(table: Metric) -> bool {
    use Metric as M;
    matches!(
        table,
        M::AppsInstalled
            | M::AtmosChanges
            | M::AudioPrograms
            | M::AppsStartup
            | M::DockPinned
            | M::AgentsInstalled
            | M::BluetoothDevices
            | M::BluetoothNearby
            | M::DiagnosticsProblems
            | M::DisksDrives
            | M::InputDevices
            | M::NetworkListening
            | M::NetworkWifiNetworks
            | M::SystemProcesses
    )
}

/// A slider in the card of an entry.
#[derive(Clone, Debug)]
pub struct Slide {
    /// Empty where there is nothing else to an entry: then it stands beside its name, in a single row.
    pub label: &'static str,
    pub lever: Lever,
    /// None while it isn't known, or if it can't be.
    pub value: Option<f64>,
    /// Said when it can't be.
    pub none: &'static str,
    /// Whether what it sets is muted, and what changes that.
    pub mute: Option<(bool, Call)>,
}

/// A picker whose options run an action.
#[derive(Clone)]
pub struct Pick {
    pub label: &'static str,
    pub now: String,
    pub options: Vec<Offered>,
    pub choose: Rc<dyn Fn(&str) -> Call>,
    /// Whether Ctrl+Z takes it back. What is on trial first has a way back of its own.
    pub goes_back: bool,
}

#[derive(Clone)]
pub struct Button {
    pub label: String,
    pub does: Does,
    /// Asked first.
    pub confirm: Option<String>,
    /// What its dialog is called, when it isn't the label and what the button belongs to.
    pub title: Option<String>,
    /// What the name of its row is the name of, for its dialog to say: "Remove Firefox?" would be about the browser, and
    /// not "the shortcut for" it.
    pub of: &'static str,
    /// What it needs to know.
    pub fields: Vec<Field>,
    /// What it does, for the dialog that asks for those.
    pub tells: String,
    /// A file to choose first.
    pub asks: Option<Asks>,
    /// It takes something away.
    pub danger: bool,
}

#[derive(Clone)]
pub enum Does {
    Run(Call),
    Set(Metric, Value),
    /// Asks for a new text.
    Edit(Metric),
    /// Counts a problem no more, or again.
    Ignore(String),
    /// Copies this, to use it elsewhere.
    Copy(&'static str),
}

impl Button {
    pub(super) fn run(label: &str, call: Call) -> Button {
        Button {
            label: label.into(),
            does: Does::Run(call),
            confirm: None,
            title: None,
            of: "",
            fields: Vec::new(),
            tells: String::new(),
            asks: None,
            danger: false,
        }
    }

    pub(super) fn confirm(mut self, question: impl Into<String>) -> Button {
        self.confirm = Some(question.into());
        self.danger = true;
        self
    }

    pub(super) fn of(mut self, kind: &'static str) -> Button {
        self.of = kind;
        self
    }

    pub(super) fn field(mut self, field: Field) -> Button {
        self.fields.push(field);
        self
    }

    pub(super) fn tells(mut self, what: &str) -> Button {
        self.tells = what.into();
        self
    }

    /// Where its progress is found in [`crate::metrics::Feed::work`].
    pub fn key(&self) -> String {
        match &self.does {
            Does::Run(call) => call.key(),
            Does::Set(metric, _) | Does::Edit(metric) => metric.name().into(),
            Does::Ignore(problem) => format!("ignore {problem}"),
            Does::Copy(what) => format!("copy {what}"),
        }
    }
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
        self.detail == HIDDEN
    }

    /// What is copied from the menu of its row besides its name, and what that is called there.
    pub fn copied(&self) -> (&'static str, &str) {
        // It may have something before it, such as when that crashed.
        let path = self.detail.rsplit(" · ").next().filter(|last| last.starts_with('/') || last.starts_with("~/"));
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

    pub(super) fn detail(mut self, detail: impl Into<String>) -> Entry {
        self.detail = detail.into();
        self
    }

    /// What something says about itself, unless that is only its name once more.
    pub(super) fn about(self, about: String) -> Entry {
        let repeats = about.trim().to_lowercase() == self.title.to_lowercase();
        self.detail(if repeats { String::new() } else { about })
    }

    /// What it says and the command it runs, which is there where there is room for both.
    pub(super) fn runs(self, says: &str, command: String) -> Entry {
        let mut entry = self.about(command).command();
        entry.detail = joined(&[says, &entry.code]);
        entry
    }

    /// A detail that is nothing but a command.
    pub(super) fn command(mut self) -> Entry {
        self.code = self.detail.clone();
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
            let said = [&self.title, &self.detail, &self.value, amount, &self.exact, &keys, &close];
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

/// These with a single row for each series, and below their headings.
pub fn gathered(all: Vec<&Entry>) -> Vec<&Entry> {
    let row = |entry| match entry {
        &Entry { series: Series::Later, .. } => None,
        Entry { series: Series::First(row), .. } => Some(&**row),
        entry => Some(entry),
    };
    all.into_iter().flat_map(|entry| entry.heading.as_deref().into_iter().chain(row(entry))).collect()
}

/// Tells entries with the same title apart: by what only some of them have in their detail, like
/// the number of a process, or else by their place among them.
pub fn tell_apart(all: &mut [Entry]) {
    let mut same: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, entry) in all.iter().enumerate() {
        same.entry(entry.title.trim()).or_default().push(i);
    }
    let same: Vec<_> = same.into_values().filter(|same| same.len() > 1).collect();
    for same in same {
        let parts = |i: usize| all[i].detail.split(" · ");
        let shared = parts(same[0]).filter(|part| same.iter().all(|&i| parts(i).any(|p| p == *part)));
        let shared: Vec<&str> = shared.collect();
        let own = |&i: &usize| parts(i).filter(|part| !shared.contains(part)).collect::<Vec<_>>().join(", ");
        let mut apart: Vec<String> = same.iter().map(own).collect();
        let different: HashSet<&String> = apart.iter().filter(|own| !own.is_empty()).collect();
        if different.len() < same.len() {
            apart = (1..=same.len()).map(|n| format!("{n} of {}", same.len())).collect();
        }
        for (i, apart) in same.into_iter().zip(apart) {
            all[i].apart = apart;
        }
    }
}

/// The rows that a list's own search finds for a lower-case query. If none has every word, those that do but
/// for a typo. Shortcuts are found by their keys, too, the ones with just these first.
pub fn sought<'a>(all: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    sought_in(&all.iter().collect::<Vec<_>>(), query)
}

/// The same in the rows of more than one list.
pub fn sought_in<'a>(all: &[&'a Entry], query: &str) -> Vec<&'a Entry> {
    let by_keys = |chord: &Chord| {
        let rank = |entry: &&'a Entry| Some((entry.keys.iter().filter_map(|keys| chord.rank(keys)).min()?, *entry));
        let mut found: Vec<(_, &'a Entry)> = all.iter().filter_map(rank).collect();
        found.sort_by_key(|(rank, _)| *rank);
        found
    };
    let chord = Chord::of(query).filter(|_| all.iter().any(|entry| !entry.keys.is_empty()));
    let begun = chord.as_ref().map(by_keys).unwrap_or_default();
    let whole: Vec<&Entry> = begun.iter().filter(|(rank, _)| *rank < 2).map(|(_, entry)| *entry).collect();
    if !whole.is_empty() || begun.is_empty() && chord.is_some_and(|chord| chord.is_sure() || only_keys(query).is_some())
    {
        return whole;
    }
    // What is half typed may become a key or a word.
    let mut found: Vec<&Entry> = begun.into_iter().map(|(_, entry)| entry).collect();
    let by_words =
        all.iter().copied().filter(|entry| entry.matches(query) && !found.iter().any(|had| std::ptr::eq(*had, *entry)));
    let by_words: Vec<&Entry> = by_words.collect();
    found.extend(by_words);
    if !found.is_empty() || query.is_empty() {
        return found;
    }
    let single = Chord::single(query).map(|chord| by_keys(&chord)).unwrap_or_default();
    if !single.is_empty() {
        return single.into_iter().map(|(_, entry)| entry).collect();
    }
    let near: Vec<&Entry> = all.iter().copied().filter(|entry| entry.nearly_matches(query)).collect();
    if near.is_empty() { all.iter().copied().filter(|entry| resembles(&entry.title, query)).collect() } else { near }
}

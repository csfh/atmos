//! What each page holds, as data. The window draws it, asks atmosd for the metrics in it, and
//! searches it, so a setting is written down in one place.
//!
//! How a setting is drawn follows from the kind of its metric: a toggle is a switch, a level a
//! slider, a choice a picker. Lists are built from their rows in [`lists`].

mod attention;
mod chords;
mod entry;
mod hubs;
mod lists;
mod places;
mod rules;
mod search;
#[cfg(test)]
mod tests;
mod words;

pub use attention::*;
pub use chords::{combination, only_keys, sequence};
pub use entry::*;
pub use lists::{
    DisplayChanged, display_name, displays_back, file_would_change, hook_title, is_of_rate, named, option_name,
    told_of_display, told_of_missed,
};
pub use places::*;
pub use rules::*;
pub use search::{
    MOST, Names, THINGS, any_called, find, finding, fitting, found_in, is_app_before, is_named, known_as, marks,
    nearly, options, resembles, telling, things, things_like, things_to_do, told_by, without_asides,
};
pub use words::*;

use std::rc::Rc;

use crate::hub::Hub;
use crate::metrics::{Action, Call, Chart, Metric, Reading, State, Value};
use crate::state::{AppState, Asks, Field, Span};

/// A titled block of a page.
pub struct Section {
    pub title: &'static str,
    pub items: &'static [Item],
}

pub enum Item {
    /// A setting, or a reading when atmosd can't change it.
    Set(Metric, &'static str, &'static str),
    /// A reading with the buttons that change it, each there while it would do something.
    With(Metric, &'static str, &'static str, &'static [(While, Run)]),
    Run(Run),
    List(List),
    /// Opens another page.
    Link(Hub),
    Note(&'static str),
    /// How a metric went over time.
    Chart(Metric, &'static str),
    /// Something with a drawing of its own, and the metrics it shows.
    Draw(Drawing, &'static [Metric]),
}

/// What a reading has to say for a button to be there.
#[derive(Clone, Copy)]
pub enum While {
    Always,
    Is(bool),
    Says(&'static str),
    /// Anything but this.
    Not(&'static str),
}

impl While {
    /// Without a value there is no telling, so what might help is there. What the machine doesn't
    /// have can't be changed.
    fn holds(self, now: &Reading) -> bool {
        match (self, now.values.get("")) {
            (While::Always, _) => true,
            (_, None) => matches!(now.state, State::Failed | State::Denied),
            (While::Is(on), Some(value)) => *value == Value::Flag(on),
            (While::Says(what), Some(value)) => *value == Value::Text(what.into()),
            (While::Not(what), Some(value)) => *value != Value::Text(what.into()),
        }
    }
}

/// The buttons of an [`Item::With`] that are there with this reading.
pub fn offered(runs: &'static [(While, Run)], now: &Reading) -> impl Iterator<Item = &'static Run> {
    runs.iter().filter(move |(when, _)| when.holds(now)).map(|(_, run)| run)
}

/// A button for an action.
pub struct Run {
    pub action: Action,
    pub args: &'static [(&'static str, Arg)],
    pub label: &'static str,
    pub hint: &'static str,
    pub button: &'static str,
    /// Asked first. Empty when it just happens.
    pub confirm: &'static str,
    pub fields: &'static [Field],
    pub asks: Option<Asks>,
    pub count: Option<Count>,
    pub each: Option<Each>,
}

/// What has to be chosen in a menu, which is there in place of the button and called as that is: the argument it
/// is for, what there is, and what to call it.
pub type Each = (&'static str, &'static [&'static str], fn(&str) -> String);

/// The table of what a button is for, and what to say of that many rows.
pub type Count = (Metric, fn(usize) -> String);

#[derive(Clone, Copy)]
pub enum Arg {
    Text(&'static str),
    Flag(bool),
}

pub struct List {
    /// The first is the table; the rows may need more. None when the window knows them itself.
    pub metrics: &'static [Metric],
    pub rows: fn(&AppState) -> Vec<Entry>,
    /// Said when there are no rows.
    pub none: &'static str,
    /// How something comes to be in it, for a list that a page is there for. Without rows that takes the
    /// place of the whole card.
    pub filled: Option<&'static str>,
    /// That is good news, not just an empty list.
    pub well: bool,
    /// It can be long, so it gets a field to search it.
    pub find: Option<&'static str>,
    /// What only this one has, where its search looks through another, too: "Show all 219 desktop shortcuts" counts
    /// other rows than that does.
    pub holds: Option<&'static str>,
    /// The list on its page whose search looks through this one, too, by its key. Where it finds nothing in it,
    /// this one doesn't show.
    pub along: Option<&'static str>,
    /// What its rows are in the order of, and what else they can be: by their switches, if it is called as these
    /// are, or else by [`Entry::weight`]. All stand over the rows, where a press sorts by them, once there are
    /// enough rows to search.
    pub orders: &'static [&'static str],
    /// What stands over its rows.
    pub heads: Option<Heads>,
    /// It can have hundreds of rows, which are made once for each reading, not each time it is drawn.
    /// They must say nothing but what is in the readings of `metrics`, or those that the log is named by.
    pub kept: bool,
    /// It has thousands, always in the order of their names.
    pub long: bool,
}

/// What the rows of a list are, and what is in the columns beside them.
#[derive(Clone, Copy)]
pub struct Heads {
    pub rows: &'static str,
    pub beside: Columns,
}

#[derive(Clone, Copy)]
pub enum Columns {
    /// What their switches do.
    Switches(&'static str),
    /// What their value is, where it doesn't say so by itself.
    Value(&'static str),
    /// What their value and their amount are.
    Amounts([&'static str; 2]),
    /// What their value is, which stands before their buttons, and what their switches do.
    Both(&'static str, &'static str),
}

impl Columns {
    /// What their switches do, if they have any.
    pub fn switches(self) -> Option<&'static str> {
        match self {
            Columns::Switches(what) | Columns::Both(_, what) => Some(what),
            Columns::Value(_) | Columns::Amounts(_) => None,
        }
    }

    /// What their value and their amount are called, if they are.
    pub fn names(self) -> [Option<&'static str>; 2] {
        match self {
            Columns::Switches(_) => [None, None],
            Columns::Value(value) | Columns::Both(value, _) => [Some(value), None],
            Columns::Amounts([value, amount]) => [Some(value), Some(amount)],
        }
    }
}

/// How many wallpapers show before the button for the rest.
pub const WALLPAPERS: usize = 6;

/// A list this long gets its search field.
pub const SEARCHED: usize = 10;

/// The rows of a list, the readings they were made from, and which of its orders they are in.
pub type Made = (Vec<Option<Rc<Reading>>>, Rc<Vec<Entry>>, usize);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawing {
    Vitals,
    /// Whether anything needs attention. It is always there, so that nothing moves once it is known.
    Wellness,
    Quick,
    Favorites,
    Threads,
    Memory,
    Span,
    Desktop,
    Themes,
    Wallpapers,
    /// The sets of app icons.
    IconSets,
    Accents,
    Machine,
    /// How the displays sit beside each other, where there are several.
    Arrangement,
}

impl Drawing {
    /// What is chosen in it, what that is called, and the key of where that is.
    fn chooses(self) -> Option<(Metric, &'static str, &'static str)> {
        Some(match self {
            Drawing::Themes => (Metric::AppearanceTheme, "Theme", "themes"),
            Drawing::Wallpapers => (Metric::AppearanceWallpaper, "Wallpaper", "wallpapers"),
            Drawing::IconSets => (Metric::AppearanceIcons, "App icons", "icon-sets"),
            Drawing::Accents => (Metric::AppearanceAccent, "Accent color", Metric::AppearanceAccent.name()),
            _ => return None,
        })
    }
}

const fn set(metric: Metric, label: &'static str, hint: &'static str) -> Item {
    Item::Set(metric, label, hint)
}

const fn with(metric: Metric, label: &'static str, hint: &'static str, runs: &'static [(While, Run)]) -> Item {
    Item::With(metric, label, hint, runs)
}

const fn run(action: Action, label: &'static str, hint: &'static str, button: &'static str) -> Run {
    Run { action, args: &[], label, hint, button, confirm: "", fields: &[], asks: None, count: None, each: None }
}

const fn list(metrics: &'static [Metric], rows: fn(&AppState) -> Vec<Entry>, none: &'static str) -> List {
    List {
        metrics,
        rows,
        none,
        filled: None,
        well: false,
        find: None,
        holds: None,
        along: None,
        orders: &[],
        heads: None,
        kept: false,
        long: false,
    }
}

impl Run {
    const fn args(mut self, args: &'static [(&'static str, Arg)]) -> Run {
        self.args = args;
        self
    }

    const fn confirm(mut self, question: &'static str) -> Run {
        self.confirm = question;
        self
    }

    const fn fields(mut self, fields: &'static [Field]) -> Run {
        self.fields = fields;
        self
    }

    const fn count(mut self, table: Metric, says: fn(usize) -> String) -> Run {
        self.count = Some((table, says));
        self
    }

    const fn each(mut self, each: Each) -> Run {
        self.each = Some(each);
        self
    }

    const fn file(mut self, asks: Asks) -> Run {
        self.asks = Some(asks);
        self
    }

    const fn item(self) -> Item {
        Item::Run(self)
    }

    pub fn call(&self) -> Call {
        self.args.iter().fold(Call::new(self.action), |call, (name, arg)| match arg {
            Arg::Text(text) => call.with(name, *text),
            Arg::Flag(on) => call.with(name, *on),
        })
    }

    pub fn button(&self) -> Button {
        Button {
            label: self.button.into(),
            does: Does::Run(self.call()),
            confirm: (!self.confirm.is_empty()).then(|| self.confirm.into()),
            // Its row already says what it does, as in "Remove the fingerprint".
            title: Some(match self.action {
                // From whatever page, and not a service or a program.
                Action::PowerRestart => "Restart the machine?".into(),
                Action::PowerShutDown => "Shut down the machine?".into(),
                _ if self.confirm.is_empty() => self.label.into(),
                _ => format!("{}?", self.label),
            }),
            of: "",
            fields: self.fields.to_vec(),
            // What follows is about its row.
            tells: self.hint.split_inclusive(". ").next().unwrap_or_default().trim_end().into(),
            asks: self.asks,
            // As in a list, what has to be confirmed takes something away.
            danger: !self.confirm.is_empty(),
        }
    }
}

impl List {
    const fn find(mut self, what: &'static str) -> List {
        self.find = Some(what);
        self
    }

    const fn holds(mut self, what: &'static str) -> List {
        self.holds = Some(what);
        self
    }

    const fn filled(mut self, how: &'static str) -> List {
        self.filled = Some(how);
        self
    }

    const fn well(mut self) -> List {
        self.well = true;
        self
    }

    const fn orders(mut self, names: &'static [&'static str]) -> List {
        self.orders = names;
        self
    }

    const fn heads(mut self, rows: &'static str, beside: Columns) -> List {
        self.heads = Some(Heads { rows, beside });
        self
    }

    const fn along(mut self, other: &'static str) -> List {
        self.along = Some(other);
        self
    }

    const fn kept(mut self) -> List {
        self.kept = true;
        self
    }

    const fn long(mut self) -> List {
        self.long = true;
        self.kept()
    }

    const fn item(self) -> Item {
        Item::List(self)
    }

    pub fn table(&self) -> Option<Metric> {
        self.metrics.first().copied()
    }

    /// Its rows as they are now, told apart.
    pub fn entries(&self, s: &AppState) -> Rc<Vec<Entry>> {
        let order = self.table().map_or(0, |table| s.order_of(table));
        let switches = self.heads.and_then(|heads| heads.beside.switches());
        let by_switch = self.orders.get(order).is_some_and(|name| switches == Some(*name));
        let make = || {
            let mut all = (self.rows)(s);
            tell_apart(&mut all);
            if all.len() > SEARCHED && by_switch {
                // What is on, what is off, and what can't be either.
                all.sort_by_key(|entry| entry.switch.as_ref().map_or(2, |(_, on, _)| usize::from(!on)));
            } else if all.len() > SEARCHED && order > 0 {
                all.sort_by(|a, b| b.weight.total_cmp(&a.weight));
            }
            Rc::new(all)
        };
        let Some(table) = self.table().filter(|&table| self.kept && s.metrics.held(table).is_some()) else {
            return make();
        };
        let named = if table == Metric::AtmosChanges { &s.logged[..] } else { &[] };
        let of = || self.metrics.iter().chain(named).map(|&metric| s.metrics.held(metric));
        if let Some((from, all, was)) = s.made.borrow().get(&table)
            && from
                .iter()
                .map(Option::as_ref)
                .map(|held| held.map(Rc::as_ptr))
                .eq(of().map(|held| held.map(Rc::as_ptr)))
            && *was == order
        {
            return all.clone();
        }
        let all = make();
        let mut made = s.made.borrow_mut();
        // Those of a page that isn't open any more take room for nothing.
        made.retain(|&table, _| s.metrics.held(table).is_some());
        made.insert(table, (of().map(Option::<&_>::cloned).collect(), all.clone(), order));
        all
    }
}

impl Item {
    /// What tells it apart on its page, and names its element.
    pub fn key(&self) -> String {
        match self {
            Item::Set(metric, ..) | Item::With(metric, ..) => metric.name().into(),
            Item::Run(run) => run.call().key(),
            Item::List(list) => format!("list {}", list.table().map_or("own", Metric::name)),
            Item::Link(hub) => format!("open-{}", hub.slug()),
            Item::Note(text) => format!("note {}", text.chars().take(24).collect::<String>()),
            Item::Chart(metric, _) => format!("chart {}", metric.name()),
            Item::Draw(drawing, _) => format!("draw {drawing:?}"),
        }
    }

    /// The list that it is, if its rows may change places from one reading to the next. Long ones
    /// are in the order of their names.
    pub fn reorders(&self) -> Option<&List> {
        if let Item::List(list) = self { Some(list).filter(|list| !list.long && list.table().is_some()) } else { None }
    }

    /// The metrics it shows.
    pub fn metrics(&self) -> &[Metric] {
        match self {
            Item::Set(metric, ..) | Item::With(metric, ..) | Item::Chart(metric, _) => std::slice::from_ref(metric),
            Item::List(list) => list.metrics,
            Item::Draw(_, metrics) => metrics,
            Item::Run(_) | Item::Link(_) | Item::Note(_) => &[],
        }
    }

    /// The buttons it can have.
    pub fn runs(&self) -> Vec<&Run> {
        match self {
            Item::Run(run) => vec![run],
            Item::With(.., runs) => runs.iter().map(|(_, run)| run).collect(),
            _ => Vec::new(),
        }
    }

    /// Drawn on the page itself, not as a row of a card.
    pub fn free(&self) -> bool {
        matches!(self, Item::Draw(..) | Item::Chart(..))
    }
}

/// The sections of a page.
pub fn of(hub: Hub) -> &'static [Section] {
    hubs::of(hub)
}

/// What the window itself needs on every page: its colors, how large it is, its corners, how it moves, changes
/// on trial, and what needs attention.
const ALWAYS: [Metric; 8] = [
    Metric::AppearanceColors,
    Metric::AppearanceTextSize,
    Metric::WindowsRounding,
    Metric::AccessibilityReduceMotion,
    Metric::AccessibilityHighContrast,
    Metric::AtmosTrials,
    Metric::DiagnosticsProblems,
    // The menu of the service has its switch.
    Metric::HistoryCollecting,
];

/// The metrics to read while a page is open.
pub fn metrics(hub: Hub) -> Vec<Metric> {
    let items = || of(hub).iter().flat_map(|s| s.items);
    let shown = items().flat_map(|item| item.metrics().iter().copied());
    let counted = items().flat_map(Item::runs).filter_map(|run| run.count.map(|(table, _)| table));
    let told = items().flat_map(|item| item.metrics().iter().flat_map(|metric| told_with(*metric)).copied());
    let mut all: Vec<_> = ALWAYS.into_iter().chain(shown).chain(counted).chain(told).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The charts of a page over a time span.
pub fn charts(hub: Hub, span: Span) -> Vec<Chart> {
    let (span_ms, points) = span.steps();
    let charted = of(hub).iter().flat_map(|s| s.items).filter_map(|item| match item {
        Item::Chart(metric, _) => Some(Chart { metric: *metric, span_ms, points }),
        _ => None,
    });
    charted.collect()
}

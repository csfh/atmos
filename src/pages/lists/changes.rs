//! What was changed, in the words of the pages. atmosd says what can be undone or made again.

use std::time::{SystemTime, UNIX_EPOCH};

use super::{entries, head, joined};
use crate::hub::Hub;
use crate::metrics::{Action, AppsInstalledRow, AtmosChangesRow, AtmosResetPlanRow, Metric, Turn, Unit, Value};
use crate::pages::{Button, Entry, Found, Item, Mark, deed, home_of, logged, of, setting, write};
use crate::phrases::raised;
use crate::state::AppState;

/// A change: one that was made, or one that a reset would take back.
#[derive(Clone, Copy, Default)]
pub struct Change<'a> {
    name: &'a str,
    of: Option<&'a str>,
    /// What of it changed, where the name doesn't say.
    what: Option<&'a str>,
    was: Option<&'a str>,
    now: Option<&'a str>,
    was_called: Option<&'a str>,
    now_called: Option<&'a str>,
    settings: Option<&'a [String]>,
}

impl<'a> From<&'a AtmosChangesRow> for Change<'a> {
    fn from(r: &'a AtmosChangesRow) -> Change<'a> {
        Change {
            name: &r.name,
            of: r.of_called.as_deref().or(r.of.as_deref()),
            what: r.what.as_deref(),
            was: r.was.as_deref(),
            now: r.now.as_deref(),
            was_called: r.was_called.as_deref(),
            now_called: r.now_called.as_deref(),
            settings: r.settings.as_deref(),
        }
    }
}

/// The same in the words of the pages.
pub struct Told {
    /// Where it was changed.
    pub hub: Hub,
    /// The setting there, or what was done.
    pub what: String,
    /// Which of several things it was, or nothing.
    pub of: String,
    pub was: Option<String>,
    pub now: Option<String>,
}

impl Told {
    /// What was changed: `Scale · Dell U2720Q`.
    pub fn name(&self) -> String {
        joined(&[&self.what, &self.of]).to_string()
    }

    /// From what to what it went, if that can be said.
    pub fn change(&self) -> Option<String> {
        let show = |value: &str| if value.is_empty() { "Not set".into() } else { value.to_string() };
        match (&self.was, &self.now) {
            (Some(was), Some(now)) => Some(format!("{} → {}", show(was), show(now))),
            (_, now) => now.as_deref().map(show),
        }
    }

    /// The same, and of what.
    pub fn detail(&self) -> String {
        match self.change() {
            Some(change) if !self.of.is_empty() => format!("{}: {change}", self.of),
            change => change.unwrap_or_else(|| self.of.clone()),
        }
    }

    /// What to say of it once it was undone, or made again.
    pub fn turned(&self, turn: Turn) -> String {
        let known = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());
        match (turn, known(&self.was), known(&self.now)) {
            (Turn::Undo, Some(was), _) => format!("Back to {was}"),
            (Turn::Undo, ..) => "Undone".into(),
            (_, _, Some(now)) if self.was.is_some() => format!("Changed to {now} again"),
            _ => "Done again".into(),
        }
    }
}

/// What is set of Atmos itself has no row on a page, but a place that it shows in.
fn of_atmos(name: &str) -> Option<(Hub, &'static str)> {
    match Metric::from_name(name)? {
        Metric::AtmosFavorites => Some((Hub::Favorites, "Pages")),
        Metric::AtmosChartSpan => Some((Hub::Monitor, "Time range")),
        Metric::AtmosCompactSidebar => Some((Hub::Home, "Compact sidebar")),
        Metric::AtmosListOrders => Some((Hub::Home, "Sorted lists")),
        _ => None,
    }
}

/// Where it was changed.
fn home(name: &str) -> Option<Found> {
    if let Some((hub, _)) = of_atmos(name) {
        return Some(Found::page(hub));
    }
    let of_action = || Action::from_name(name).and_then(deed).map(|(hub, _)| Found::page(hub));
    Metric::from_name(name).and_then(home_of).or_else(of_action)
}

/// Tells a change as the pages would.
pub fn told(s: &AppState, change: Change) -> Told {
    let show = |value: &str| match Metric::from_name(change.name).and_then(|m| Some((m, logged(m, value)?))) {
        Some((metric, value)) => named(s, metric, &value),
        None => value.into(),
    };
    let mut told = Told {
        hub: home(change.name).map_or(Hub::Changes, |home| home.hub),
        what: change.what.map_or_else(|| setting(change.name).name, Into::into),
        of: change.of.unwrap_or_default().into(),
        was: change.was_called.map(Into::into).or_else(|| change.was.map(show)),
        now: change.now_called.map(Into::into).or_else(|| change.now.map(show)),
    };
    if let Some((_, what)) = of_atmos(change.name) {
        told.what = what.into();
    }
    match Action::from_name(change.name) {
        // They stand as before, and only the places are others.
        Some(Action::DisplaysArrange) if told.was == told.now => {
            (told.was, told.now) = (None, told.now.map(|now| format!("{now}, moved along")));
        }
        // The menus have the size and the rate each by itself. Which it is shows only here: atmosd makes one change of
        // several that follow each other at once.
        Some(Action::DisplaysSetMode) => {
            let [was, now] = [change.was, change.now].map(|mode| mode?.split_once('@'));
            if let (Some((was, before)), Some((now, after))) = (was, now)
                && was == now
            {
                (told.what, told.was, told.now) =
                    ("Refresh rate".into(), Some(format!("{before} Hz")), Some(format!("{after} Hz")));
            }
        }
        _ => {}
    }
    if let Some(settings) = change.settings {
        let count = settings.len();
        told.now = Some(format!("{count} setting{}", if count == 1 { "" } else { "s" }));
    }
    told
}

/// The changes that were made, the latest first.
pub fn changes(s: &AppState) -> Vec<Entry> {
    let mut groups: Vec<(usize, &str, &str)> = Vec::new();
    let mut out = Vec::new();
    for r in s.metrics.table::<AtmosChangesRow>() {
        let (name, title) = past(r.at);
        if groups.last().is_none_or(|(_, last, _)| *last != name) {
            groups.push((out.len(), name, title));
        }
        let told = told(s, (&r).into());
        let undone = if r.undone == Some(true) { "undone" } else { "" };
        let entry = Entry::new(&*r.id, setting_of(&told))
            .detail(joined(&[&told.detail(), undone]))
            .value(Unit::Moment.format(r.at))
            .mark(Mark::Page(told.hub));
        let mut entry = Entry {
            leads: home(&r.name).map(|home| (home, String::new())),
            exact: r.when.clone().unwrap_or_default(),
            ..entry
        };
        for (can, turn) in [(r.undo, Turn::Undo), (r.redo, Turn::Redo)] {
            if can == Some(true) {
                entry = entry.button(Button::turn(turn, r.clone()));
            }
        }
        out.push(entry);
    }
    head(&mut out, &groups);
    out
}

/// What a reset would do: a setting goes back to what it was, and a file goes, or loses what Atmos wrote into it.
pub fn reset_plan(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AtmosResetPlanRow| {
        let password = if r.password == Some(true) { "asks for your password" } else { "" };
        if let Some(file) = &r.file {
            return Entry::new(&*r.id, &**file)
                .detail(joined(&[&raised(r.does.as_deref().unwrap_or_default()), password]))
                .mark(Mark::Page(Hub::Changes));
        }
        // It goes from what is now to what was.
        let back = Change {
            name: r.name.as_deref().unwrap_or_default(),
            of: r.of_called.as_deref().or(r.of.as_deref()),
            what: r.what.as_deref(),
            was: r.now.as_deref(),
            now: r.was.as_deref(),
            was_called: r.now_called.as_deref(),
            now_called: r.was_called.as_deref(),
            settings: None,
        };
        let told = told(s, back);
        let entry = Entry::new(&*r.id, setting_of(&told)).mark(Mark::Page(told.hub));
        match r.why_not {
            Some(why) => Entry { alert: true, ..entry.detail(joined(&[&told.detail(), &why])) },
            None => entry.detail(joined(&[&told.detail(), password])),
        }
    })
}

/// What was changed, with the page that has it: a width alone could be anything's.
fn setting_of(told: &Told) -> String {
    format!("{}: {}", told.hub.label(), told.what)
}

/// Which of the groups a change is in by its age, of which its row tells days from the first whole one on.
fn past(at: f64) -> (&'static str, &'static str) {
    const DAY: f64 = 86_400_000.0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0;
    match (now - at) / DAY {
        days if days < 1.0 => ("day", "Last 24 hours"),
        days if days < 7.0 => ("week", "Last 7 days"),
        days if days < 30.0 => ("month", "Last 30 days"),
        _ => ("older", "Older changes"),
    }
}

/// What a value is called where it is chosen.
pub(super) fn named(s: &AppState, metric: Metric, value: &Value) -> String {
    match value {
        Value::Text(ids) if metric == Metric::DockApps => {
            let apps = s.metrics.table::<AppsInstalledRow>();
            let name = |id: &str| apps.iter().find(|app| app.id == id).map_or(id.to_string(), |app| app.name.clone());
            if ids.is_empty() { "No apps".into() } else { ids.split(", ").map(name).collect::<Vec<_>>().join(", ") }
        }
        Value::Text(slugs) if metric == Metric::AtmosFavorites => {
            let pages: Vec<_> = slugs.split(' ').filter_map(Hub::from_slug).map(Hub::label).collect();
            if pages.is_empty() { "None".into() } else { pages.join(", ") }
        }
        Value::Text(orders) if metric == Metric::AtmosListOrders => {
            let sorted: Vec<_> = orders.split(", ").filter_map(sorted).collect();
            if sorted.is_empty() { "None".into() } else { sorted.join(", ") }
        }
        _ => write(metric, value),
    }
}

/// The list in `software.packages 1` and what it is sorted by, as its page has both.
fn sorted(order: &str) -> Option<String> {
    let (table, order) = order.split_once(' ')?;
    let (table, order) = (Metric::from_name(table)?, order.parse::<usize>().ok()?);
    Hub::ALL.iter().find_map(|hub| {
        let items = of(*hub).iter().flat_map(|section| section.items);
        let mut lists = items.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        let by = lists.find(|list| list.table() == Some(table))?.orders.get(order)?;
        Some(format!("{} by {}", hub.label(), by.to_lowercase()))
    })
}

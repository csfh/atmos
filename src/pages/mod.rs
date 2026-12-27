//! What each page holds, as data. The window draws it, asks atmosd for the metrics in it, and
//! searches it, so a setting is written down in one place.
//!
//! How a setting is drawn follows from the kind of its metric: a toggle is a switch, a level a
//! slider, a choice a picker. Lists are built from their rows in [`lists`].

mod attention;
mod buttons;
mod chords;
mod entry;
mod hubs;
mod lists;
mod places;
mod rules;
mod search;
mod section;
mod shortcuts;
mod tables;
#[cfg(test)]
mod tests;
mod words;

pub use attention::*;
pub use buttons::{Arg, Count, Each, Run, While, offered};
pub use chords::{CAP, CAP_PAD, beside, combination, keys_of, only_keys, sequence};
pub use entry::*;
pub use lists::{Change, Told, controls_of, file_would_change, told, told_of_missed, trouble};
pub use places::*;
pub use rules::*;
pub use search::{
    MOST, Names, THINGS, any_called, find, finding, fitting, found_in, is_app_before, is_named, known_as, marks,
    nearly, options, resembles, telling, things, things_like, things_to_do, told_by, without_asides,
};
pub use section::{Drawing, Item, Section, chart_key, link_key, list_key};
pub use shortcuts::{SHORTCUTS, Shortcut};
pub use tables::{Columns, Heads, List, Made, SEARCHED};
pub use words::*;

use crate::hub::Hub;
use crate::metrics::{Chart, Metric};
use crate::state::Span;

/// How many wallpapers show before the button for the rest.
pub const WALLPAPERS: usize = 6;

/// The sections of a page.
pub fn of(hub: Hub) -> &'static [Section] {
    hubs::of(hub)
}

/// What is set of Atmos itself, and shows on every page.
pub const OWN: [Metric; 4] =
    [Metric::AtmosFavorites, Metric::AtmosCompactSidebar, Metric::AtmosChartSpan, Metric::AtmosListOrders];

/// What the window itself needs on every page, too: its colors, how large it is, its corners, how it moves, the
/// changes that can be undone or are on trial, and what needs attention.
const ALWAYS: [Metric; 8] = [
    Metric::AppearanceColors,
    Metric::AppearanceTextSize,
    Metric::WindowsRounding,
    Metric::AccessibilityReduceMotion,
    Metric::AccessibilityHighContrast,
    Metric::AtmosChanges,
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
    let mut all: Vec<_> = OWN.into_iter().chain(ALWAYS).chain(shown).chain(counted).chain(told).collect();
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

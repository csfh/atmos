//! What a page is made of: sections, and the items in them.

use super::buttons::{Run, While};
use super::tables::List;
use crate::hub::Hub;
use crate::metrics::Metric;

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
    pub(super) fn chooses(self) -> Option<(Metric, &'static str, &'static str)> {
        Some(match self {
            Drawing::Themes => (Metric::AppearanceTheme, "Theme", "themes"),
            Drawing::Wallpapers => (Metric::AppearanceWallpaper, "Wallpaper", "wallpapers"),
            Drawing::IconSets => (Metric::AppearanceIcons, "App icons", "icon-sets"),
            Drawing::Accents => (Metric::AppearanceAccent, "Accent color", Metric::AppearanceAccent.name()),
            _ => return None,
        })
    }
}

/// What the keys of lists and of charts begin with.
const LIST: &str = "list ";
const CHART: &str = "chart ";

/// The key of the list that shows this table, on every page that has it.
pub fn list_key(table: Metric) -> String {
    format!("{LIST}{}", table.name())
}

/// The key of the chart of this metric.
pub fn chart_key(metric: Metric) -> String {
    format!("{CHART}{}", metric.name())
}

/// The key of the row that leads to this page.
pub fn link_key(hub: Hub) -> String {
    format!("open-{}", hub.slug())
}

/// The key of the list of the window's own shortcuts, which no table has.
pub(super) const OWN_LIST: &str = "list own";

/// What a key is about, without the word that a list or a chart has in front.
pub(super) fn bare(key: &str) -> &str {
    [LIST, CHART].iter().find_map(|kind| key.strip_prefix(kind)).unwrap_or(key)
}

pub(super) const fn set(metric: Metric, label: &'static str, hint: &'static str) -> Item {
    Item::Set(metric, label, hint)
}

pub(super) const fn with(
    metric: Metric,
    label: &'static str,
    hint: &'static str,
    runs: &'static [(While, Run)],
) -> Item {
    Item::With(metric, label, hint, runs)
}

impl Item {
    /// The setting that it is the row of.
    pub fn sets(&self) -> Option<Metric> {
        match self {
            Item::Set(metric, ..) => Some(*metric),
            _ => None,
        }
    }

    /// What tells it apart on its page, and names its element.
    pub fn key(&self) -> String {
        match self {
            Item::Set(metric, ..) | Item::With(metric, ..) => metric.name().into(),
            Item::Run(run) => run.call().key(),
            Item::List(list) => list.table().map_or_else(|| OWN_LIST.into(), list_key),
            Item::Link(hub) => link_key(*hub),
            Item::Note(text) => format!("note {}", text.chars().take(24).collect::<String>()),
            Item::Chart(metric, _) => chart_key(*metric),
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
}

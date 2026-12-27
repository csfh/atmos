//! How much room the lists of a page take before they are read.

use rune::tok::space;

use super::lists::FIND;
use super::long_list::height;
use crate::hub::Hub;
use crate::memory::{Room, room_key};
use crate::metrics::Metric;
use crate::pages::{self, Drawing, Entry, Item, List};
use crate::state::AppState;
use crate::ui::kit::{CONTROL, LOW_ROW, SWITCH, TALL_ROW, control_width, explained_height, value_width};

// Lists

type Measure = Box<dyn Fn(&AppState) -> Room>;

/// The lists of a page that have to be read, the themes and wallpapers included: what their room is remembered
/// by, their table, and the room they take.
pub fn lists(hub: Hub) -> impl Iterator<Item = (String, Metric, Measure)> {
    pages::of(hub).iter().flat_map(|section| section.items).filter_map(move |item| match item {
        Item::List(list) => {
            Some((room_key(hub, &item.key()), list.table()?, Box::new(|s: &_| room(s, list)) as Measure))
        }
        Item::Draw(drawing @ (Drawing::Themes | Drawing::Wallpapers | Drawing::IconSets), _) => {
            let table = match drawing {
                Drawing::Themes => Metric::AppearanceThemes,
                Drawing::IconSets => Metric::AppearanceIconSets,
                _ => Metric::AppearanceWallpapers,
            };
            let count = move |s: &AppState| Room { rows: s.metrics.get(table).rows.len(), height: 0.0, low: 0 };
            Some((table.name().into(), table, Box::new(count)))
        }
        _ => None,
    })
}

/// How many rows of a list show before "Show more".
pub(super) const FIRST: usize = 20;

/// How many of so many rows show where `most` do at first. One or two more aren't worth a button.
pub(super) fn shown_of(all: usize, most: usize) -> usize {
    if all <= most.saturating_add(2) { all } else { most }
}

/// The room a list takes with nothing searched for and nothing more shown.
pub(super) fn room(s: &AppState, list: &List) -> Room {
    let all = list.entries(s);
    if all.is_empty() && is_moot(s, list) {
        return Room::NONE;
    }
    let searched = list.find.is_some() && all.len() > pages::SEARCHED;
    let all = pages::gathered(all.iter().collect());
    let shown = shown_of(all.len(), FIRST);
    /// The line between two rows of an entry. It is thinner on some screens, which matters little.
    const HAIR: f32 = 1.0;
    // Those that take measuring are as high as two lines, or a little higher.
    let high = |entry: &&Entry| match entry.explains && !entry.heads {
        true => explained(s.scroll.width.get().unwrap_or(super::PAGE), entry),
        false => height(entry, HAIR).unwrap_or(TALL_ROW),
    };
    let mut heights: Vec<f32> = all[..shown].iter().map(high).collect();
    let low = heights.iter().enumerate().filter(|(_, height)| **height <= LOW_ROW).fold(0, |low, (i, _)| low | 1 << i);
    if searched {
        heights.push(FIND);
    }
    if shown < all.len() {
        heights.push(CONTROL + 2.0 * space::S1);
    }
    Room { rows: heights.len(), height: heights.iter().sum(), low }
}

/// How high the row of an entry is that has all of its detail, however many lines that takes.
fn explained(page: f32, entry: &Entry) -> f32 {
    let control = match entry {
        Entry { switch: Some(_), .. } => SWITCH.0,
        Entry { value, .. } if !value.is_empty() => value_width(value, true),
        _ => control_width(page),
    };
    explained_height(page, &entry.title, &entry.detail, control)
}

pub(super) fn is_moot(s: &AppState, list: &List) -> bool {
    list.table().is_some_and(|table| pages::is_moot(s, table))
}

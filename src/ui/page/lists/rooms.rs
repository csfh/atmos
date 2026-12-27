//! How much room the lists of a page take, for when they are read again.

use atmos_metrics::view::Entry;
use rune::tok::space;

use super::gathered::gathered;
use super::long::height;
use super::search::FIND;
use crate::feed::{Drawn, Item};
use crate::memory::{Room, room_key};
use crate::state::{AppState, is_searched};
use crate::ui::kit::{CONTROL, LOW_ROW, SWITCH, TALL_ROW, control_width, explained_height, joined, value_width};
use crate::ui::page::PAGE;

/// The room that each list of the open page takes, the themes, the wallpapers and the displays included, and what it is remembered by.
pub fn rooms(s: &AppState) -> impl Iterator<Item = (String, Room)> {
    let hub = s.active_hub;
    let there = s.feed.page().into_iter().flat_map(|page| page.items()).filter_map(move |item| {
        let room = match &item.drawn {
            Drawn::Themes(all) | Drawn::Wallpapers(all) | Drawn::IconSets(all) => {
                Room { rows: all.choices.len(), ..Room::default() }
            }
            Drawn::Arrangement(of) => Room { rows: of.displays.len(), ..Room::default() },
            _ if item.list.is_some() => room(s, item),
            _ => return None,
        };
        Some((room_key(hub, &item.key), room))
    });
    // Those that atmosd has left out once it had read them.
    let gone = s.feed.page().into_iter().flat_map(|page| page.left_out());
    there.chain(gone.map(move |key| (room_key(hub, key), Room::NONE)))
}

/// How many rows of a list show before "Show more".
pub(super) const FIRST: usize = 20;

/// How many of so many rows show where `most` do at first. One or two more aren't worth a button.
pub(super) fn shown_of(all: usize, most: usize) -> usize {
    if all <= most.saturating_add(2) { all } else { most }
}

/// The room a list takes with nothing searched for and nothing more shown.
fn room(s: &AppState, item: &Item) -> Room {
    /// The line between two rows of an entry. It is thinner on some screens, which matters little.
    const HAIR: f32 = 1.0;
    let all = gathered(s.steadied(item), true);
    let shown = shown_of(all.len(), FIRST);
    // Those that take measuring are as high as two lines, or a little higher.
    let high = |row: &_| height(row, HAIR).unwrap_or_else(|| explained(s.scroll.width.get().unwrap_or(PAGE), row.entry));
    let mut heights: Vec<f32> = all[..shown].iter().map(high).collect();
    let low = heights.iter().enumerate().filter(|(_, height)| **height <= LOW_ROW).fold(0, |low, (i, _)| low | 1 << i);
    if is_searched(item) {
        heights.push(FIND);
    }
    if shown < all.len() {
        heights.push(CONTROL + 2.0 * space::S1);
    }
    let icons = item.rows.iter().any(|entry| entry.mark.is_some());
    Room { rows: heights.len(), height: heights.iter().sum(), low, icons }
}

/// How high the row of an entry is that has all of its detail, however many lines that takes.
fn explained(page: f32, entry: &Entry) -> f32 {
    if !entry.explains {
        return TALL_ROW;
    }
    let control = match entry {
        Entry { switch: Some(_), .. } => SWITCH.0,
        Entry { value, .. } if !value.is_empty() => value_width(value, true),
        _ => control_width(page),
    };
    explained_height(page, &entry.title, &joined(&entry.detail), control)
}

//! The rows of a list of a page, with its search and what stands over them.

mod found;
mod gathered;
mod heads;
mod heir;
mod long;
mod looked;
mod nothing;
mod reading;
mod remark;
mod rooms;
mod search;

use std::rc::Rc;

use rune::El;
use rune::tok::space;

pub use rooms::rooms;
pub use search::with_results;

pub(super) use found::Search;
pub(super) use gathered::Shown;
pub(super) use heir::heir;
pub(super) use looked::looked_at;
pub(super) use nothing::unfilled;
pub(super) use remark::remark_row;

use super::entry::{Beside, entry_rows};
use crate::feed::Item;
use crate::state::{SEARCHED, safe};
use crate::ui::kit::{self, Rest, Ui, good_row, note_row};
use gathered::gathered;
use heads::heads_row;
use long::long_list;
use reading::still_read;
use rooms::{FIRST, shown_of};
use search::search_rows;

/// How high the heading of a group of rows is, with more room above it than below.
pub(super) const HEADING: f32 = 40.0;

/// All that stands in the card of a list.
pub(super) fn entries(u: &Ui, item: &Rc<Item>) -> Vec<El> {
    let Some(list) = &item.list else { return Vec::new() };
    let (s, p, key) = (u.s, u.p, &*item.key);
    if item.reading {
        return still_read(u, item, list);
    }
    let all = s.steadied(item);
    let mut out = Vec::new();
    if let Some(remark) = remark_row(u, item) {
        out.push(remark);
    } else if all.is_empty() {
        let row = if list.well { good_row } else { note_row };
        out.push(row(p, &safe(key), &list.none));
    }
    let search = Search::of(s, item);
    let found = search.rows(item, &all);
    // What a row that stands for several says doesn't count as one.
    let count = found.len();
    let found = gathered(found, search.query().is_empty());
    if search.is_here(item) {
        out.extend(search_rows(u, list, &search, found.len()));
    }
    // Of all, so that nothing moves sideways while searching.
    let beside = Beside::of(p, &item.rows).within(&search, list);
    let heads = list.heads.as_ref().filter(|_| !found.is_empty());
    out.extend(heads.map(|heads| heads_row(u, item, heads, Some(&beside), search.is_here(item))));

    let shown = shown_of(found.len(), s.long.shown.get(key).copied().unwrap_or(FIRST));
    if all.len() <= SEARCHED || all.iter().any(|entry| entry.moves.is_some()) {
        out.extend((0..found.len()).flat_map(|i| entry_rows(u, key, &found, i, &beside)));
    } else if shown > 0 {
        let rows = long_list(u, key, &found[..shown], &beside);
        // On their way to other places they would lie over each other.
        out.push(if list.restless { rows.instant_changes() } else { rows });
    }
    let rest = if shown < found.len() {
        Some(Rest::More(heir(s, key, &found[..shown], &found[shown..])))
    } else {
        (s.long.shown.contains_key(key) && shown_of(found.len(), FIRST) < found.len()).then_some(Rest::Fewer)
    };
    let what = if list.holds.is_empty() { &list.find } else { &list.holds };
    out.extend(rest.map(|which| kit::rest(p, key, count, what, which).py(space::S1)));
    out
}

//! What the search of a list has found in it, or in the one that goes along with it.

use std::collections::{HashMap, HashSet};

use atmos_protocol::view::{Entry, Sought};

use crate::feed::Item;
use crate::state::{AppState, is_searched};

/// The search that looks through a list.
pub(in crate::ui::page) struct Search<'a> {
    /// The key of the list whose search it is. None where none is long enough to have one.
    pub(super) list: Option<&'a str>,
    /// What is typed there.
    pub(in crate::ui::page) typed: &'a str,
    /// What that has found. It may still be of fewer letters.
    pub(in crate::ui::page) sought: Option<&'a Sought>,
    /// How many rows it looks through.
    pub(super) of: usize,
}

impl<'a> Search<'a> {
    pub(super) fn of(s: &'a AppState, item: &'a Item) -> Search<'a> {
        let list = searched_by(s, item);
        // What is still in the field of a list that has become too short to search finds and marks nothing.
        let typed = list.map_or("", |list| s.typed(list));
        let goes_along = |other: &Item, list: &str| other.list.as_ref().is_some_and(|other| other.along == list);
        let of = list.map_or(0, |list| {
            s.lists().filter(|other| other.key == list || goes_along(other, list)).map(|other| other.rows.len()).sum()
        });
        let sought = list.filter(|_| !typed.trim().is_empty()).and_then(|list| s.feed.sought(list));
        Search { list, typed, sought, of }
    }

    /// Whether its field stands over the rows of this list.
    pub(super) fn is_here(&self, item: &Item) -> bool {
        self.list == Some(&*item.key)
    }

    pub(super) fn query(&self) -> &str {
        self.typed.trim()
    }

    /// Those of a list that it finds, or `all` of them while nothing is known of that.
    pub(super) fn rows(&self, item: &Item, all: &[&'a Entry]) -> Vec<&'a Entry> {
        let Some(sought) = self.sought else { return all.to_vec() };
        let found = sought.rows.get(&item.key).map(Vec::as_slice).unwrap_or_default();
        if item.list.as_ref().is_some_and(|list| list.restless) {
            // They keep their places under the pointer.
            let found: HashSet<&String> = found.iter().collect();
            return all.iter().filter(|entry| found.contains(&entry.key)).copied().collect();
        }
        let rows: HashMap<&str, &Entry> = all.iter().map(|entry| (&*entry.key, *entry)).collect();
        found.iter().filter_map(|key| rows.get(&**key).copied()).collect()
    }
}

fn searched_by<'a>(s: &'a AppState, item: &'a Item) -> Option<&'a str> {
    if is_searched(item) {
        return Some(&item.key);
    }
    let along = &*item.list.as_ref()?.along;
    s.long_lists().find(|key| *key == along)
}

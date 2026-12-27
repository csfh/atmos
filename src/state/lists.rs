//! The parts of long lists that are built and shown.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use atmos_metrics::view::Kind;

use super::{AppState, safe};
use crate::feed::Item;

/// How many rows a list has at most without a search.
pub const SEARCHED: usize = 10;

#[derive(Default)]
pub struct Long {
    /// The rows that are built of a list that is too long to build whole, by the list's key.
    pub in_view: BTreeMap<String, Range<usize>>,
    /// The long list that is in the window, by its key, as last drawn.
    pub looked_at: RefCell<Option<String>>,
    pub built: BTreeMap<String, Range<usize>>,
    /// How many rows of a long list are shown, by list.
    pub shown: BTreeMap<String, usize>,
}

impl AppState {
    /// The lists of the open page.
    pub fn lists(&self) -> impl Iterator<Item = &Rc<Item>> {
        self.feed.page().into_iter().flat_map(|page| page.items()).filter(|item| item.kind == Kind::List)
    }

    /// Those that are long enough to be searched, by key.
    pub fn long_lists(&self) -> impl Iterator<Item = &str> {
        self.lists().filter(|item| is_searched(item)).map(|item| item.key.as_str())
    }

    /// Goes to the search field of the long list that is looked at, or of the one after `from`, with what
    /// was typed there selected. Where there is none, to the search in the sidebar.
    pub fn search_list(&mut self, from: Option<&str>) {
        let next = match from {
            Some(from) => self.long_lists().skip_while(|key| *key != from).nth(1),
            None => {
                let seen = self.long.looked_at.borrow();
                self.long_lists().find(|key| Some(*key) == seen.as_deref()).or_else(|| self.long_lists().next())
            }
        };
        let next = next.map(str::to_string);
        if let Some(from) = from {
            self.field(from).focused = false;
        }
        let Some(key) = next else { return self.open_search() };
        self.scroll.to = Some(safe(&key));
        let edit = self.field(&key);
        (edit.anchor, edit.focus, edit.focused) = (0, edit.text.len(), true);
    }
}

/// Whether a list is long enough by now to be searched.
pub fn is_searched(item: &Item) -> bool {
    item.rows.len() > SEARCHED && item.list.as_ref().is_some_and(|list| !list.find.is_empty())
}

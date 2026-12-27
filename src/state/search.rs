//! The search in the sidebar. atmosd finds what there is.

use atmos_protocol::Hub;
use atmos_protocol::view::{Place, Result as Found};
use rune::TextEdit;

use super::{AppState, safe};

/// What is searched for in the sidebar, and which of the results is chosen.
#[derive(Default)]
pub struct Search {
    /// The search field of the sidebar. `query` follows its text.
    pub field: TextEdit,
    pub query: String,
    /// Search was opened from the icon rail, so the full sidebar stays until a hub is chosen or
    /// Escape. Focus can't say this: pressing a hub takes it before the release lands.
    pub open: bool,
    /// The row of the highlighted search result. The first one is, unless this names another.
    pub row: Option<String>,
    /// The highlighted result is to be opened once it is known: Return was pressed before that.
    pub entered: bool,
}

/// The key of the row of a result. That of a page is the one that it has in the list of all pages.
pub fn result_key(found: &Found) -> String {
    match &found.place {
        Place { page, key, .. } if key.is_empty() => format!("nav-{page}"),
        Place { page, key, entry, .. } => safe(format!("nav-{page} {key} {entry}").trim_end()),
    }
}

impl AppState {
    /// Has atmosd look for what is typed in the sidebar, and in the lists of the page. It begins as soon as somebody
    /// is about to type something, as reading what there is on this machine takes a moment.
    pub fn follow_searches(&mut self) {
        let searches = self.search.field.focused || self.searching();
        self.feed.search(searches.then_some(self.search.query.trim()));
        let lists: Vec<_> =
            self.long_lists().map(|key| (key.to_string(), self.typed(key).trim().to_string())).collect();
        for (list, query) in lists {
            self.feed.seek(&list, &query);
        }
    }

    /// What the search has found, for all that is typed or for a little less.
    pub fn found(&self) -> &[Found] {
        if self.searching() { &self.feed.found().results } else { &[] }
    }

    /// Whether that is for all that is typed.
    pub fn has_found(&self) -> bool {
        self.feed.found().query == self.search.query.trim()
    }

    /// Whether the sidebar lists what a search found, in place of the pages.
    pub fn searching(&self) -> bool {
        !self.search.query.trim().is_empty()
    }

    /// Which of the results is highlighted.
    pub fn highlighted(&self) -> usize {
        let row = self.search.row.as_ref();
        row.and_then(|row| self.found().iter().position(|found| result_key(found) == *row)).unwrap_or(0)
    }

    /// Opens what a search found, with the focus.
    pub fn go(&mut self, found: &Found) {
        let Some(hub) = Hub::from_slug(&found.page) else { return };
        if found.all {
            return self.go_on_in(hub, &found.place.key, &found.place.find);
        }
        self.open(hub);
        self.clear_search();
        self.arrive_at(found.place.clone());
    }

    /// Opens the highlighted result, once what is typed has been looked for. Says whether it did, and the page if
    /// that is one.
    pub fn enter(&mut self) -> Option<Option<Hub>> {
        if !self.search.entered || !self.has_found() {
            return None;
        }
        self.search.entered = false;
        // With nothing to open, what was typed stays to be put right.
        let chosen = self.found().get(self.highlighted())?.clone();
        self.go(&chosen);
        self.arrival.pressed = !chosen.all;
        Some(Hub::from_slug(&chosen.page).filter(|_| chosen.place.key.is_empty()))
    }

    pub fn open_search(&mut self) {
        self.search.field.focused = true;
        self.search.open = true;
    }

    /// Opens the search with these words in it, to go on typing after them.
    pub fn look_for(&mut self, words: &str) {
        self.search.field = TextEdit::new(words);
        self.search.field.set_selection(words.len(), words.len());
        self.search.query = words.into();
        self.search.row = None;
        self.open_search();
    }

    /// Goes on with the search of the sidebar in a list of a page.
    pub fn go_on_in(&mut self, hub: Hub, list: &str, query: &str) {
        self.open(hub);
        self.clear_search();
        self.search.field.focused = false;
        self.scroll.to = Some(safe(list));
        let edit = self.field(list);
        *edit = TextEdit::new(query);
        edit.focused = true;
    }

    /// Shows the shortcuts of this window.
    pub fn show_shortcuts(&mut self) {
        self.open(Hub::Keybindings);
        self.clear_search();
        self.arrive_at(Place { page: Hub::Keybindings.slug().into(), key: "list window".into(), ..Place::default() });
    }

    pub fn clear_search(&mut self) {
        self.arrival.landing = None;
        self.search = Search { field: std::mem::take(&mut self.search.field), ..Search::default() };
        self.search.field.clear();
    }
}

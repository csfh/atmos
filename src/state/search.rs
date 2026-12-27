//! The search in the sidebar.

use std::cell::RefCell;
use std::rc::Rc;

use rune::TextEdit;

use super::AppState;
use super::visits::{Added, Landing};
use crate::hub::Hub;
use crate::metrics::{Action, Metric, State, Work};
use crate::pages::{self, Found, Item, List};
use crate::phrases::{no_match, unused};
use crate::ui::kit::safe;

/// What is searched for in the sidebar, and found.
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
    /// What the search in the sidebar finds by name.
    pub names: RefCell<Option<Rc<pages::Names>>>,
}

impl AppState {
    /// Goes to the row that a toast is about once the lists of the page are read. Says whether they are.
    pub fn seek(&mut self) -> bool {
        let Some(key) = self.arrival.seeking.take() else { return false };
        let items = || pages::of(self.active_hub).iter().flat_map(|section| section.items);
        let lists = || items().filter_map(|item| if let Item::List(list) = item { Some((item, list)) } else { None });
        if lists().any(|(_, list)| list.metrics.iter().any(|m| self.metrics.awaits(*m))) {
            self.arrival.seeking = Some(key);
            return false;
        }
        // The button may be gone by now, as that to restart what has failed is. Then it is any row of the
        // same thing. A hook that is off has another file.
        let thing = |key: &str| key.split_once(' ').map(|(_, thing)| thing.trim_end_matches(".sample").to_string());
        let of = thing(&key);
        let find = |fits: &dyn Fn(&str) -> bool| {
            lists().find_map(|(item, list)| {
                let entries = list.entries(self);
                let entry = entries.iter().find(|entry| entry.work_keys().any(|own| fits(&own)))?;
                Some((item.key(), entry.key.clone(), entry.title.clone()))
            })
        };
        let found = find(&|own| own == key).or_else(|| find(&|own| of.is_some() && thing(own) == of));
        let Some((list, entry, title)) = found else {
            self.arrival.landing = Some(Landing::Start);
            return true;
        };
        let row = format!("{list} {entry}");
        self.uncover(&list, &title);
        self.arrival.landing = Some(Landing::At(safe(&row), Vec::new()));
        self.scroll.to = Some(safe(&row));
        self.arrival.sought = Some(row);
        true
    }

    /// Marks what was just added once its list has it, and returns the key of its row, to scroll to. The focus
    /// stays, for whoever adds another.
    pub fn show_added(&mut self, clock: f64) -> Option<String> {
        /// In seconds. Whoever does something else by then isn't to be led away from it.
        const LONG: f64 = 5.0;
        match self.metrics.work(&self.arrival.added.as_ref()?.by) {
            // One of the same name may be there already, which is why it can't be added.
            Some(Work::Busy) => return None,
            Some(Work::Failed(..)) => self.arrival.added = None,
            _ => {}
        }
        let added = self.arrival.added.as_mut()?;
        let late = clock > *added.until.get_or_insert(clock + LONG);
        if late || self.overlay.is_some() {
            self.arrival.added = None;
            return None;
        }
        let entries = pages::list_of(self.active_hub, &added.list)?.entries(self);
        let added = self.arrival.added.as_ref()?;
        let at = entries.iter().position(|entry| match (&added.key, &added.had) {
            (Some(key), _) => entry.key == *key,
            (None, Some(had)) => !had.contains(&entry.key),
            (None, None) => entry.title == added.name,
        })?;
        let row = format!("{} {}", added.list, entries[at].key);
        let Added { list, name, new, had, .. } = self.arrival.added.take()?;
        let name = if had.is_some() { entries[at].title.to_string() } else { name };
        self.arrival.told = if new { format!("{name} was added to the list") } else { String::new() };
        self.told_star = false;
        // What is searched for there might hide it, and so might the button for more.
        self.form.fields.remove(&list);
        if entries.len() > pages::SEARCHED {
            self.long.shown.insert(list.clone(), usize::MAX);
        }
        // Of a very long list only the rows near the window are built, and there is no scrolling to others.
        self.long.built.insert(list, at.saturating_sub(5)..at + 6);
        let key = safe(&row);
        self.arrival.sought = Some(row);
        Some(key)
    }

    /// Has a list of the open page show the row of this name, however long it is.
    fn uncover(&mut self, list: &str, name: &str) {
        // In a list that has a search, it is searched for.
        let searched = pages::list_of(self.active_hub, list).filter(|of| of.find.is_some());
        let all = searched.map_or(0, |of| of.entries(self).len());
        if all > pages::SEARCHED {
            *self.field(list) = TextEdit::new(name.trim());
        }
        if list == "themes" {
            self.look.dark_themes = None;
        }
        // It may be among those that only show when all do.
        self.long.shown.insert(list.into(), usize::MAX);
    }

    /// What the sidebar lists while somebody searches: pages, then settings, then what has a name of its own.
    /// That comes first if it is called what is asked for, and no page or setting is. So does a setting before
    /// the pages. Those of a kind are always together.
    pub fn found(&self) -> Vec<Found> {
        let mut things = pages::things(self, &self.search.query);
        if pages::only_keys(&self.search.query).is_some() {
            // Nothing else has keys, and what has a word that is called like one says nothing of them.
            return things;
        }
        let to_do = things.is_empty();
        if to_do {
            things = pages::things_to_do(self, &self.search.query);
        }
        // A guess at what was meant would be in the way of a thing that is called just that.
        let find = match () {
            () if things.is_empty() => pages::find,
            () if to_do => pages::finding,
            () => pages::fitting,
        };
        let mut found = find(&self.search.query);
        // A button that this machine has no use for isn't there to be led to, but its page is.
        let needless: Vec<_> = Action::ALL.iter().filter(|a| pages::is_needless(self, **a)).map(|a| a.name()).collect();
        if let Some(at) = found.iter().position(|f| f.key.as_deref().is_some_and(|key| needless.contains(&key))) {
            let page = Found::page(found.remove(at).hub);
            if !found.contains(&page) {
                found.insert(at, page);
            }
        }
        // Of what this machine doesn't have, one is enough: both would say the same.
        let mut told = Vec::new();
        found.retain(|found| {
            let none = pages::missing_here(self, found).map(|why| (found.name().to_string(), why));
            let again = none.as_ref().is_some_and(|none| told.contains(none));
            told.extend(none);
            !again
        });
        self.put_missing_last(&mut found);
        if let Some(first) = found.first().map(|first| first.key.is_some()) {
            found.sort_by_key(|found| found.key.is_some() != first);
        }
        let named = to_do && things.first().is_some_and(|thing| pages::is_named(thing, &self.search.query));
        // "Change keyboard" is about the layout rather than about the keyboard that is connected.
        let asked = if to_do { pages::without_asides(&self.search.query) } else { self.search.query.clone() };
        if named || !things.is_empty() && !pages::any_called(&found, &asked) {
            things.extend(found);
            return things;
        }
        let before = |thing: &Found| pages::is_app_before(thing, &found, &self.search.query);
        if !to_do && things.iter().any(before) {
            let (mut first, last): (Vec<_>, Vec<_>) =
                things.into_iter().partition(|thing| !thing.is_shortcut() && !thing.is_service());
            first.sort_by_key(|thing| !before(thing));
            first.extend(found);
            first.extend(last);
            return first;
        }
        let guess = things.is_empty() && pages::fitting(&self.search.query).is_empty();
        found.extend(if guess { pages::things_like(self, &self.search.query) } else { things });
        found
    }

    /// Puts settings that this machine doesn't have below those that fit as well. One that is called what is asked for
    /// stays above others that only have to do with it, or it would seem that there is nothing to know of it.
    fn put_missing_last(&self, found: &mut Vec<Found>) {
        let asked = pages::telling(&self.search.query);
        let called = |f: &Found| asked.split_whitespace().all(|w| !pages::marks(f.name(), w, usize::MAX).is_empty());
        let is_setting = |f: &Found| f.key.is_some() && f.thing.is_none();
        let (missing, there): (Vec<_>, Vec<_>) =
            found.drain(..).partition(|f| is_setting(f) && pages::missing_here(self, f).is_some());
        *found = there;
        let pages = found.iter().take_while(|f| !is_setting(f)).count();
        // From the last, so that those of one place keep their order.
        for one in missing.into_iter().rev() {
            let fits =
                |f: &Found| is_setting(f) && pages::missing_here(self, f).is_none() && (called(f) || !called(&one));
            let at = found.iter().rposition(fits).map_or(pages, |at| at + 1);
            found.insert(at, one);
        }
    }

    /// What a search says that found nothing. Who looks for keys mostly wants to know whether they are free, which
    /// can be told once the shortcuts were read.
    pub fn nothing_found(&self) -> (String, bool) {
        let read = matches!(self.metrics.get(Metric::KeysShortcuts).state, State::Ok | State::Stale);
        match pages::only_keys(&self.search.query).filter(|_| read) {
            Some(keys) => (unused(&keys), true),
            None => (no_match(&self.search.query), false),
        }
    }

    /// Whether the sidebar lists what a search found, in place of the pages.
    pub fn searching(&self) -> bool {
        !self.search.query.trim().is_empty()
    }

    /// Which of the results is highlighted.
    pub fn highlighted(&self, found: &[Found]) -> usize {
        found.iter().position(|f| Some(f.row()) == self.search.row).unwrap_or(0)
    }

    /// Opens what search found.
    pub fn go(&mut self, found: &Found) {
        if let Some(list) = found.key.as_ref().filter(|_| found.is_all()) {
            return self.go_on_in(found.hub, list);
        }
        self.open(found.hub);
        self.arrival.sought = if found.thing.is_some() { found.place() } else { found.key.clone() };
        self.scroll.to = found.place().as_deref().map(safe);
        // What was typed there might hide it.
        let list = found.key.as_ref().and_then(|key| pages::list_of(found.hub, key));
        if let Some(other) = list.and_then(|list| list.along) {
            self.form.fields.remove(other);
        }
        if let Some((list, thing)) = found.key.as_ref().zip(found.thing.as_ref()) {
            self.uncover(list, &thing.name);
        }
        self.clear_search();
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

    /// Looks for what the sidebar has no result for among the packages. There are too many to read all of
    /// them for each search.
    pub fn search_packages(&mut self) {
        self.go_on_in(Hub::Software, &format!("list {}", Metric::SoftwarePackages.name()));
    }

    /// Goes on with the search of the sidebar in a list of a page.
    fn go_on_in(&mut self, hub: Hub, list: &str) {
        let query = self.search.query.trim().to_string();
        self.open(hub);
        self.clear_search();
        self.search.field.focused = false;
        self.scroll.to = Some(safe(list));
        let edit = self.field(list);
        *edit = TextEdit::new(&query);
        edit.focused = true;
    }

    /// Goes to the search field of the long list that is looked at, or of the one after `from`, with what
    /// was typed there selected. Where there is none, to the search in the sidebar.
    pub fn search_list(&mut self, from: Option<&str>) {
        let next = match from {
            Some(from) => self.long_lists().skip_while(|key| key != from).nth(1),
            None => {
                let seen = self.long.looked_at.borrow();
                self.long_lists().find(|key| Some(key) == seen.as_ref()).or_else(|| self.long_lists().next())
            }
        };
        if let Some(from) = from {
            self.field(from).focused = false;
        }
        let Some(key) = next else { return self.open_search() };
        self.scroll.to = Some(safe(&key));
        let edit = self.field(&key);
        (edit.anchor, edit.focus, edit.focused) = (0, edit.text.len(), true);
    }

    /// The lists of the page that have a search once they are long.
    fn searched_lists(&self) -> impl Iterator<Item = (String, &'static List)> + use<> {
        let items = pages::of(self.active_hub).iter().flat_map(|section| section.items);
        items.filter_map(|item| match item {
            Item::List(list) if list.find.is_some() => Some((item.key(), list)),
            _ => None,
        })
    }

    /// Those that are long enough by now.
    pub fn long_lists(&self) -> impl Iterator<Item = String> {
        let long = |list: &List| list.entries(self).len() > pages::SEARCHED;
        self.searched_lists().filter(move |(_, list)| long(list)).map(|(key, _)| key)
    }

    pub fn clear_search(&mut self) {
        self.arrival.landing = None;
        self.search.open = false;
        self.search.field.clear();
        self.search.query.clear();
        self.search.row = None;
    }
}

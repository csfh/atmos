//! Keeping the rows of lists in place under the pointer and the keyboard.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use atmos_protocol::Hub;
use atmos_protocol::view::Entry;

use super::{AppState, safe};
use crate::feed::{Item, Section};

/// The lists of a page as they were read, and what tells the rows that each had.
pub struct Rows {
    hub: Hub,
    read: Vec<Rc<Item>>,
    hashes: BTreeMap<String, u64>,
}

/// What keeps the rows of lists in their places while somebody is about to use one.
#[derive(Default)]
pub struct Still {
    /// The sections with the pointer and the keyboard, by title. The rows of their lists stay where they are:
    /// one must not go from under the pointer just as its button is pressed, or be left out with
    /// the focus on it.
    pub over: Option<String>,
    pub reached: Option<String>,
    /// The item with the pointer, by its key, if it is below a list of its section.
    pub over_row: Option<String>,
    /// The key of what is to stay where it is of all that, and how many rows were above it.
    pub above: Option<(String, usize)>,
    /// The places of those rows, by list.
    pub steady: BTreeMap<String, Vec<String>>,
    /// The rows of the open page as of the last reading: see [`AppState::rows_changed`].
    pub rows: Option<Rows>,
    /// How often each restless list was read since the page was opened, and as what last.
    pub looks: BTreeMap<String, (usize, Option<Rc<Item>>)>,
    /// Where the pointer was seen last, and when it moved or the page was scrolled since that was opened. One that
    /// only happens to rest where a page opens aims at nothing.
    pub pointer_at: Option<(f32, f32)>,
    pub stirred: Rc<Cell<Option<Instant>>>,
}

/// The key of a section of a page.
pub fn section_key(title: &str) -> String {
    safe(&format!("section-{title}"))
}

/// The key of a row of a list.
pub fn row_key(list: &str, entry: &Entry) -> String {
    format!("{list} {}", entry.key)
}

/// The key of a setting that a row of a list has in a row of its own.
pub fn setting_key(list: &str, entry: &Entry, label: &str) -> String {
    format!("{list} {} {label}", entry.key)
}

impl AppState {
    fn sections(&self) -> &[Section] {
        self.feed.page().map_or(&[], |page| &page.sections)
    }

    /// Keeps the rows of the lists with the pointer, the keyboard or the open menu of a row where they are, with
    /// a place at the end for those that came since. The other lists are free to change.
    pub fn hold_rows(&mut self) {
        let mut had = std::mem::take(&mut self.still.steady);
        let over = self.still.over.as_deref().filter(|_| self.still.stirred.get().is_some());
        let held = [over, self.still.reached.as_deref(), self.menu_section()];
        let held = self.sections().iter().filter(|section| held.contains(&Some(section.title.as_str())));
        let mut steady = BTreeMap::new();
        for item in held.flat_map(|section| &section.items).filter(|item| changes_places(item)) {
            let rows = in_places(had.get(&item.key), &item.rows);
            let mut order = had.remove(&item.key).unwrap_or_default();
            let mut left: BTreeSet<&str> = rows.iter().map(|entry| entry.key.as_str()).collect();
            order.retain(|row| left.remove(row.as_str()));
            order.extend(rows.iter().filter(|entry| left.contains(entry.key.as_str())).map(|entry| entry.key.clone()));
            steady.insert(item.key.clone(), order);
        }
        self.still.steady = steady;
        self.still.above = self.rows_above();
    }

    /// Notes where the pointer is, and says whether it has moved.
    pub fn stir(&mut self, at: (f32, f32)) -> bool {
        let moved = self.still.pointer_at.replace(at).is_some_and(|had| had != at);
        if moved {
            self.still.stirred.set(Some(Instant::now()));
        }
        moved
    }

    /// Lets the rows of a restless list under the pointer change places once, at their second reading. The first only says
    /// what programs did for a quarter of a second, which is no order to keep. They do as well while the pointer
    /// rests: whoever left it there wants to see which are the busiest, and none is ended without being asked
    /// about. The keyboard keeps its row.
    pub fn look_again(&mut self) {
        const RESTS: Duration = Duration::from_secs(10);
        let rests = self.still.stirred.get().is_some_and(|at| at.elapsed() >= RESTS);
        let kept = self.still.reached.as_deref().or(self.menu_section()).is_some();
        let lists: Vec<_> = self.lists().filter(|item| is_restless(item) && !item.reading).cloned().collect();
        for list in lists {
            let (times, last) = self.still.looks.entry(list.key.clone()).or_default();
            if last.as_ref().is_some_and(|last| Rc::ptr_eq(last, &list)) {
                continue;
            }
            *times += 1;
            if (*times == 2 || rests) && !kept {
                self.still.steady.remove(&list.key);
            }
            *last = Some(list);
        }
    }

    /// Whether rows of the open page came, went or changed places since this was last asked, not counting a list that
    /// came or went as a whole. Those of a restless one do all the time, and [`crate::ui::page`] sees to them.
    pub fn rows_changed(&mut self) -> bool {
        let read: Vec<_> = self.lists().filter(|item| !is_restless(item)).cloned().collect();
        let had = self.still.rows.take().filter(|had| had.hub == self.active_hub);
        // Most of what is read is something else, and going over hundreds of rows takes a while.
        let same =
            |had: &Rows| had.read.len() == read.len() && had.read.iter().zip(&read).all(|(a, b)| Rc::ptr_eq(a, b));
        if had.as_ref().is_some_and(same) {
            self.still.rows = had;
            return false;
        }
        let hash = |item: &Rc<Item>| {
            let mut rows = DefaultHasher::new();
            self.steadied(item).iter().for_each(|entry| entry.key.hash(&mut rows));
            (item.key.clone(), rows.finish())
        };
        let hashes: BTreeMap<_, _> = read.iter().map(hash).collect();
        let changed =
            had.is_some_and(|had| had.hashes.iter().any(|(list, had)| hashes.get(list).is_some_and(|now| now != had)));
        self.still.rows = Some(Rows { hub: self.active_hub, read, hashes });
        changed
    }

    /// The key of what is to stay in its place, and how many rows the lists above it have: the row with
    /// the pointer if it is below a list of its section, or else the section with the pointer or the
    /// keyboard.
    fn rows_above(&self) -> Option<(String, usize)> {
        let title = self.still.over.as_deref().or(self.still.reached.as_deref()).or(self.menu_section())?;
        let all = self.sections();
        let at = all.iter().position(|section| section.title == title)?;
        let row = self.still.over_row.as_ref();
        let row = row.and_then(|key| all[at].items.iter().position(|item| item.key == *key));
        let before = all[at].items[..row.unwrap_or(0)].iter();
        let rows = all[..at].iter().flat_map(|section| &section.items).chain(before).map(|item| item.rows.len()).sum();
        let key = row.map_or_else(|| section_key(title), |row| safe(&all[at].items[row].key));
        Some((key, rows))
    }

    /// Notes which list the keyboard has gone to, if any.
    pub fn reach(&mut self, focused: Option<&str>) {
        self.still.reached = focused.and_then(|key| self.listing(key)).map(str::to_string);
        self.hold_rows();
    }

    /// The section with the list that has the row, or a part of a row, of this key.
    fn listing(&self, key: &str) -> Option<&str> {
        let within = |list: &str| key.strip_prefix(list).is_some_and(|rest| rest.starts_with(' '));
        let has = |item: &Rc<Item>| item.list.is_some() && within(&safe(&item.key));
        self.sections().iter().find(|section| section.items.iter().any(has)).map(|section| section.title.as_str())
    }

    /// The section with the row whose menu is open. The menu has the pointer.
    fn menu_section(&self) -> Option<&str> {
        self.listing(self.menu.context.as_ref()?.row.as_deref()?)
    }

    /// The rows of a list in the places that are kept for them, if any are. Those that came since
    /// are after them. Nobody but the user moves the rows of some.
    pub fn steadied<'a>(&self, item: &'a Item) -> Vec<&'a Entry> {
        if item.rows.iter().any(|row| row.moves.is_some()) {
            return self.feed.in_order(item.rows.iter().collect());
        }
        in_places(self.still.steady.get(&item.key), &item.rows)
    }
}

/// Whether the rows of a list change places every few seconds.
fn is_restless(item: &Item) -> bool {
    item.list.as_ref().is_some_and(|list| list.restless)
}

/// Whether the rows of a list go to other places by themselves. Those of a very long one don't.
fn changes_places(item: &Item) -> bool {
    item.list.as_ref().is_some_and(|list| !list.long)
}

fn in_places<'a>(order: Option<&Vec<String>>, all: &'a [Entry]) -> Vec<&'a Entry> {
    let mut all: Vec<_> = all.iter().collect();
    let Some(order) = order else { return all };
    let places: HashMap<&str, usize> = order.iter().enumerate().map(|(i, key)| (key.as_str(), i)).collect();
    all.sort_by_key(|entry| places.get(entry.key.as_str()).copied().unwrap_or(usize::MAX));
    all
}

//! The rows of lists, which stay in place under the pointer and the keyboard.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::AppState;
use crate::Hub;
use crate::metrics::{Metric, Reading};
use crate::pages::{self, Entry, Item, Section};
use crate::ui::kit::safe;

/// The rows of a page, and the readings they were made of.
pub struct Rows {
    hub: Hub,
    read: Vec<Rc<Reading>>,
    hash: u64,
}

/// What keeps the rows of lists in their places while somebody is about to use one.
#[derive(Default)]
pub struct Still {
    /// The sections with the pointer and the keyboard. The rows of their lists stay where they are:
    /// one must not go from under the pointer just as its button is pressed, or be left out with
    /// the focus on it.
    pub over: Option<&'static Section>,
    pub reached: Option<&'static Section>,
    /// The row with the pointer, if it is below a list of its section.
    pub over_row: Option<&'static Item>,
    /// The key of what is to stay where it is of all that, and how many rows were above it.
    pub above: Option<(String, usize)>,
    /// The places of those rows, by list.
    pub steady: BTreeMap<String, Vec<String>>,
    /// The rows of the open page as of the last reading: see [`AppState::rows_changed`].
    pub rows: Option<Rows>,
    /// How often programs were read since the page was opened, and when they last were.
    pub looks: (usize, i64),
    /// Where the pointer was seen last, and when it moved or the page was scrolled since that was opened. One that
    /// only happens to rest where a page opens aims at nothing.
    pub pointer_at: Option<(f32, f32)>,
    pub stirred: Rc<Cell<Option<Instant>>>,
}

/// The parts of long lists that are built and shown.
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
    /// Keeps the rows of the lists with the pointer, the keyboard or the open menu of a row where they are, with
    /// a place at the end for those that came since. The other lists are free to change.
    pub fn hold_rows(&mut self) {
        let mut had = std::mem::take(&mut self.still.steady);
        let over = self.still.over.filter(|_| self.still.stirred.get().is_some());
        for item in
            [over, self.still.reached, self.menu_section()].into_iter().flatten().flat_map(|section| section.items)
        {
            let Some(list) = item.reorders() else { continue };
            let key = item.key();
            let rows = self.steadied(&key, list.entries(self));
            let mut order = had.remove(&key).unwrap_or_default();
            let mut left: BTreeSet<&str> = rows.iter().map(|entry| entry.key.as_str()).collect();
            order.retain(|row| left.remove(row.as_str()));
            order.extend(rows.iter().filter(|entry| left.contains(entry.key.as_str())).map(|entry| entry.key.clone()));
            self.still.steady.insert(key, order);
        }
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

    /// Lets programs under the pointer change places once, at their second reading. The first only says
    /// what they did for a quarter of a second, which is no order to keep. They do as well while the pointer
    /// rests: whoever left it there wants to see which are the busiest, and none is ended without being asked
    /// about. The keyboard keeps its row.
    pub fn look_again(&mut self) {
        const RESTS: Duration = Duration::from_secs(10);
        const PROGRAMS: Metric = Metric::SystemProcesses;
        let (times, last) = self.still.looks;
        let at = self.metrics.get(PROGRAMS).at;
        if self.metrics.awaits(PROGRAMS) || at == last {
            return;
        }
        self.still.looks = (times + 1, at);
        let rests = self.still.stirred.get().is_some_and(|at| at.elapsed() >= RESTS);
        if (times == 1 || rests) && self.still.reached.or(self.menu_section()).is_none() {
            self.still.steady.remove(&format!("list {}", PROGRAMS.name()));
        }
    }

    /// Whether rows of the open page came, went or changed places since this was last asked. Programs do all
    /// the time, and [`crate::ui::page`] sees to them.
    pub fn rows_changed(&mut self) -> bool {
        let items = pages::of(self.active_hub).iter().flat_map(|section| section.items);
        let lists = items.filter_map(|item| match item {
            Item::List(list) if list.table() != Some(Metric::SystemProcesses) => Some((item.key(), list)),
            _ => None,
        });
        let lists: Vec<_> = lists.collect();
        let read = lists.iter().flat_map(|(_, list)| list.metrics).filter_map(|metric| self.metrics.held(*metric));
        let read: Vec<_> = read.cloned().collect();
        let had = self.still.rows.take().filter(|had| had.hub == self.active_hub);
        // Most of what is read is something else, and making hundreds of rows to compare takes a while.
        let same =
            |had: &Rows| had.read.len() == read.len() && had.read.iter().zip(&read).all(|(a, b)| Rc::ptr_eq(a, b));
        if had.as_ref().is_some_and(same) {
            self.still.rows = had;
            return false;
        }
        let mut rows = DefaultHasher::new();
        for (key, list) in lists {
            key.hash(&mut rows);
            self.steadied(&key, list.entries(self)).iter().for_each(|entry| entry.key.hash(&mut rows));
        }
        let hash = rows.finish();
        self.still.rows = Some(Rows { hub: self.active_hub, read, hash });
        had.is_some_and(|had| had.hash != hash)
    }

    /// The key of what is to stay in its place, and how many rows the lists above it have: the row with
    /// the pointer if it is below a list of its section, or else the section with the pointer or the
    /// keyboard.
    fn rows_above(&self) -> Option<(String, usize)> {
        let held = self.still.over.or(self.still.reached).or(self.menu_section())?;
        let all = pages::of(self.active_hub);
        let at = all.iter().position(|section| std::ptr::eq(section, held))?;
        let row = self.still.over_row.and_then(|row| held.items.iter().position(|item| std::ptr::eq(item, row)));
        let before = held.items[..row.unwrap_or(0)].iter();
        let lists = all[..at].iter().flat_map(|section| section.items).chain(before);
        let rows = lists.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        let key = row.map_or_else(|| format!("section-{at}"), |row| safe(&held.items[row].key()));
        Some((key, rows.map(|list| list.entries(self).len()).sum()))
    }

    /// Notes which list the keyboard has gone to, if any.
    pub fn reach(&mut self, focused: Option<&str>) {
        self.still.reached = focused.and_then(|key| self.listing(key));
        self.hold_rows();
    }

    /// The section with the list that has the row, or a part of a row, of this key.
    fn listing(&self, key: &str) -> Option<&'static Section> {
        let within = |list: &str| key.strip_prefix(list).is_some_and(|rest| rest.starts_with(' '));
        let has = |item: &Item| matches!(item, Item::List(_)) && within(&safe(&item.key()));
        pages::of(self.active_hub).iter().find(|section| section.items.iter().any(has))
    }

    /// The section with the row whose menu is open. The menu has the pointer.
    fn menu_section(&self) -> Option<&'static Section> {
        self.listing(self.menu.context.as_ref()?.row.as_deref()?)
    }

    /// The rows of a list in the places that are kept for them, if any are. Those that came since
    /// are after them.
    pub fn steadied(&self, list: &str, all: Rc<Vec<Entry>>) -> Rc<Vec<Entry>> {
        // Nobody but the user moves the rows of some.
        let Some(order) = self.still.steady.get(list).filter(|_| !all.iter().any(|entry| entry.moves)) else {
            return all;
        };
        let places: HashMap<&str, usize> = order.iter().enumerate().map(|(i, key)| (key.as_str(), i)).collect();
        let place = |entry: &Entry| places.get(entry.key.as_str()).copied().unwrap_or(usize::MAX);
        if all.is_sorted_by_key(place) {
            return all;
        }
        let mut all = Rc::unwrap_or_clone(all);
        all.sort_by_key(place);
        Rc::new(all)
    }
}

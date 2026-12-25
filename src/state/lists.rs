//! The rows of lists, which stay in place under the pointer and the keyboard.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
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

impl AppState {
    /// Keeps the rows of the lists with the pointer, the keyboard or the open menu of a row where they are, with
    /// a place at the end for those that came since. The other lists are free to change.
    pub fn hold_rows(&mut self) {
        let mut had = std::mem::take(&mut self.steady);
        let over = self.over.filter(|_| self.stirred.get().is_some());
        for item in [over, self.reached, self.menu_section()].into_iter().flatten().flat_map(|section| section.items) {
            let Some(list) = item.reorders() else { continue };
            let key = item.key();
            let rows = self.steadied(&key, list.entries(self));
            let mut order = had.remove(&key).unwrap_or_default();
            let mut left: BTreeSet<&str> = rows.iter().map(|entry| entry.key.as_str()).collect();
            order.retain(|row| left.remove(row.as_str()));
            order.extend(rows.iter().filter(|entry| left.contains(entry.key.as_str())).map(|entry| entry.key.clone()));
            self.steady.insert(key, order);
        }
        self.above = self.rows_above();
    }

    /// Notes where the pointer is, and says whether it has moved.
    pub fn stir(&mut self, at: (f32, f32)) -> bool {
        let moved = self.pointer_at.replace(at).is_some_and(|had| had != at);
        if moved {
            self.stirred.set(Some(Instant::now()));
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
        let (times, last) = self.looks;
        let at = self.metrics.get(PROGRAMS).at;
        if self.metrics.awaits(PROGRAMS) || at == last {
            return;
        }
        self.looks = (times + 1, at);
        let rests = self.stirred.get().is_some_and(|at| at.elapsed() >= RESTS);
        if (times == 1 || rests) && self.reached.or(self.menu_section()).is_none() {
            self.steady.remove(&format!("list {}", PROGRAMS.name()));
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
        let had = self.rows.take().filter(|had| had.hub == self.active_hub);
        // Most of what is read is something else, and making hundreds of rows to compare takes a while.
        let same =
            |had: &Rows| had.read.len() == read.len() && had.read.iter().zip(&read).all(|(a, b)| Rc::ptr_eq(a, b));
        if had.as_ref().is_some_and(same) {
            self.rows = had;
            return false;
        }
        let mut rows = DefaultHasher::new();
        for (key, list) in lists {
            key.hash(&mut rows);
            self.steadied(&key, list.entries(self)).iter().for_each(|entry| entry.key.hash(&mut rows));
        }
        let hash = rows.finish();
        self.rows = Some(Rows { hub: self.active_hub, read, hash });
        had.is_some_and(|had| had.hash != hash)
    }

    /// The key of what is to stay in its place, and how many rows the lists above it have: the row with
    /// the pointer if it is below a list of its section, or else the section with the pointer or the
    /// keyboard.
    fn rows_above(&self) -> Option<(String, usize)> {
        let held = self.over.or(self.reached).or(self.menu_section())?;
        let all = pages::of(self.active_hub);
        let at = all.iter().position(|section| std::ptr::eq(section, held))?;
        let row = self.over_row.and_then(|row| held.items.iter().position(|item| std::ptr::eq(item, row)));
        let before = held.items[..row.unwrap_or(0)].iter();
        let lists = all[..at].iter().flat_map(|section| section.items).chain(before);
        let rows = lists.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        let key = row.map_or_else(|| format!("section-{at}"), |row| safe(&held.items[row].key()));
        Some((key, rows.map(|list| list.entries(self).len()).sum()))
    }

    /// Notes which list the keyboard has gone to, if any.
    pub fn reach(&mut self, focused: Option<&str>) {
        self.reached = focused.and_then(|key| self.listing(key));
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
        self.listing(self.context.as_ref()?.row.as_deref()?)
    }

    /// The rows of a list in the places that are kept for them, if any are. Those that came since
    /// are after them.
    pub fn steadied(&self, list: &str, all: Rc<Vec<Entry>>) -> Rc<Vec<Entry>> {
        // Nobody but the user moves the rows of some.
        let Some(order) = self.steady.get(list).filter(|_| !all.iter().any(|entry| entry.moves)) else { return all };
        let places: HashMap<&str, usize> = order.iter().enumerate().map(|(i, key)| (key.as_str(), i)).collect();
        let place = |entry: &Entry| places.get(entry.key.as_str()).copied().unwrap_or(usize::MAX);
        if all.is_sorted_by_key(place) {
            return all;
        }
        let mut all = Rc::unwrap_or_clone(all);
        all.sort_by_key(place);
        Rc::new(all)
    }

    /// Which of its orders a list is in. The first is the usual one.
    pub fn order_of(&self, table: Metric) -> usize {
        self.turned.iter().find(|(of, _)| *of == table).map_or(0, |(_, order)| *order)
    }

    /// Puts a list in one of its orders.
    pub fn turn(&mut self, table: Metric, order: usize) {
        self.turned.retain(|(had, _)| *had != table);
        if order > 0 {
            self.turned.push((table, order));
        }
        self.prefs.remember_views(self.span, &self.turned);
        // The places that were kept are those of the order before.
        self.steady.clear();
        self.hold_rows();
    }
}

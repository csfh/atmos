//! The rows of lists, which stay in place under the pointer and the keyboard.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use super::AppState;
use crate::metrics::Metric;
use crate::pages::{self, Entry, Item};
use crate::ui::kit::safe;

impl AppState {
    /// Keeps the rows of the lists with the pointer or the keyboard where they are, with a place at
    /// the end for those that came since. The other lists are free to change.
    pub fn hold_rows(&mut self) {
        let mut had = std::mem::take(&mut self.steady);
        for item in [self.over, self.reached].into_iter().flatten().flat_map(|section| section.items) {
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

    /// Lets programs under the pointer change places once, at their second reading. The first only says
    /// what they did for a quarter of a second, which is no order to keep. The keyboard keeps its row.
    pub fn look_again(&mut self) {
        const PROGRAMS: Metric = Metric::SystemProcesses;
        let (times, last) = self.looks;
        let at = self.metrics.get(PROGRAMS).at;
        if self.metrics.awaits(PROGRAMS) || at == last {
            return;
        }
        self.looks = (times + 1, at);
        if times == 1 && self.reached.is_none() {
            self.steady.remove(&format!("list {}", PROGRAMS.name()));
        }
    }

    /// Whether rows of the open page came, went or changed places since this was last asked. Programs do all
    /// the time, and [`crate::ui::page`] sees to them.
    pub fn rows_changed(&mut self) -> bool {
        let mut rows = DefaultHasher::new();
        for item in pages::of(self.active_hub).iter().flat_map(|section| section.items) {
            if let Item::List(list) = item
                && list.table() != Some(Metric::SystemProcesses)
            {
                let key = item.key();
                key.hash(&mut rows);
                self.steadied(&key, list.entries(self)).iter().for_each(|entry| entry.key.hash(&mut rows));
            }
        }
        let now = (self.active_hub, rows.finish());
        self.rows.replace(now).is_some_and(|had| had.0 == now.0 && had.1 != now.1)
    }

    /// The key of what is to stay in its place, and how many rows the lists above it have: the row with
    /// the pointer if it is below a list of its section, or else the section with the pointer or the
    /// keyboard.
    fn rows_above(&self) -> Option<(String, usize)> {
        let held = self.over.or(self.reached)?;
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
        let has = |item: &Item| {
            let within = |key: &str| key.strip_prefix(&safe(&item.key())).is_some_and(|rest| rest.starts_with(' '));
            matches!(item, Item::List(_)) && focused.is_some_and(within)
        };
        self.reached = pages::of(self.active_hub).iter().find(|section| section.items.iter().any(has));
        self.hold_rows();
    }

    /// The rows of a list in the places that are kept for them, if any are. Those that came since
    /// are after them.
    pub fn steadied(&self, list: &str, all: Rc<Vec<Entry>>) -> Rc<Vec<Entry>> {
        let Some(order) = self.steady.get(list) else { return all };
        let places: HashMap<&str, usize> = order.iter().enumerate().map(|(i, key)| (key.as_str(), i)).collect();
        let place = |entry: &Entry| places.get(entry.key.as_str()).copied().unwrap_or(usize::MAX);
        if all.is_sorted_by_key(place) {
            return all;
        }
        let mut all = Rc::unwrap_or_clone(all);
        all.sort_by_key(place);
        Rc::new(all)
    }

    /// Puts a list in the first or the other of its two orders.
    pub fn turn(&mut self, table: Metric, other: bool) {
        self.turned.retain(|had| *had != table);
        if other {
            self.turned.push(table);
        }
        self.prefs.remember_views(self.span, &self.turned);
        // The places that were kept are those of the order before.
        self.steady.clear();
        self.hold_rows();
    }
}

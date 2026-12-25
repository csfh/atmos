//! The lists of a page: where their rows come from, and what is in their columns.

use std::rc::Rc;

use super::section::Item;
use super::{Entry, tell_apart};
use crate::metrics::{Metric, Reading};
use crate::state::AppState;

pub struct List {
    /// The first is the table; the rows may need more. None when the window knows them itself.
    pub metrics: &'static [Metric],
    pub rows: fn(&AppState) -> Vec<Entry>,
    /// Said when there are no rows.
    pub none: &'static str,
    /// How something comes to be in it, for a list that a page is there for. Without rows that takes the
    /// place of the whole card.
    pub filled: Option<&'static str>,
    /// That is good news, not just an empty list.
    pub well: bool,
    /// It can be long, so it gets a field to search it.
    pub find: Option<&'static str>,
    /// What only this one has, where its search looks through another, too: "Show all 219 desktop shortcuts" counts
    /// other rows than that does.
    pub holds: Option<&'static str>,
    /// The list on its page whose search looks through this one, too, by its key. Where it finds nothing in it,
    /// this one doesn't show.
    pub along: Option<&'static str>,
    /// What its rows are in the order of, and what else they can be: by their switches, if it is called as these
    /// are, or else by [`Entry::weight`]. All stand over the rows, where a press sorts by them, once there are
    /// enough rows to search.
    pub orders: &'static [&'static str],
    /// What stands over its rows.
    pub heads: Option<Heads>,
    /// It can have hundreds of rows, which are made once for each reading, not each time it is drawn.
    /// They must say nothing but what is in the readings of `metrics`, or those that the log is named by.
    pub kept: bool,
    /// It has thousands, always in the order of their names.
    pub long: bool,
}

/// What the rows of a list are, and what is in the columns beside them.
#[derive(Clone, Copy)]
pub struct Heads {
    pub rows: &'static str,
    pub beside: Columns,
}

#[derive(Clone, Copy)]
pub enum Columns {
    /// What their switches do.
    Switches(&'static str),
    /// What their value is, where it doesn't say so by itself.
    Value(&'static str),
    /// What their value and their amount are.
    Amounts([&'static str; 2]),
    /// What their value is, which stands before their buttons, and what their switches do.
    Both(&'static str, &'static str),
}

impl Columns {
    /// What their switches do, if they have any.
    pub fn switches(self) -> Option<&'static str> {
        match self {
            Columns::Switches(what) | Columns::Both(_, what) => Some(what),
            Columns::Value(_) | Columns::Amounts(_) => None,
        }
    }

    /// What their value and their amount are called, if they are.
    pub fn names(self) -> [Option<&'static str>; 2] {
        match self {
            Columns::Switches(_) => [None, None],
            Columns::Value(value) | Columns::Both(value, _) => [Some(value), None],
            Columns::Amounts([value, amount]) => [Some(value), Some(amount)],
        }
    }
}

/// A list this long gets its search field.
pub const SEARCHED: usize = 10;

/// The rows of a list, the readings they were made from, and which of its orders they are in.
pub type Made = (Vec<Option<Rc<Reading>>>, Rc<Vec<Entry>>, usize);

pub(super) const fn list(metrics: &'static [Metric], rows: fn(&AppState) -> Vec<Entry>, none: &'static str) -> List {
    List {
        metrics,
        rows,
        none,
        filled: None,
        well: false,
        find: None,
        holds: None,
        along: None,
        orders: &[],
        heads: None,
        kept: false,
        long: false,
    }
}

impl List {
    pub(super) const fn find(mut self, what: &'static str) -> List {
        self.find = Some(what);
        self
    }

    pub(super) const fn holds(mut self, what: &'static str) -> List {
        self.holds = Some(what);
        self
    }

    pub(super) const fn filled(mut self, how: &'static str) -> List {
        self.filled = Some(how);
        self
    }

    pub(super) const fn well(mut self) -> List {
        self.well = true;
        self
    }

    pub(super) const fn orders(mut self, names: &'static [&'static str]) -> List {
        self.orders = names;
        self
    }

    pub(super) const fn heads(mut self, rows: &'static str, beside: Columns) -> List {
        self.heads = Some(Heads { rows, beside });
        self
    }

    pub(super) const fn along(mut self, other: &'static str) -> List {
        self.along = Some(other);
        self
    }

    pub(super) const fn kept(mut self) -> List {
        self.kept = true;
        self
    }

    pub(super) const fn long(mut self) -> List {
        self.long = true;
        self.kept()
    }

    pub(super) const fn item(self) -> Item {
        Item::List(self)
    }

    pub fn table(&self) -> Option<Metric> {
        self.metrics.first().copied()
    }

    /// Its rows as they are now, told apart.
    pub fn entries(&self, s: &AppState) -> Rc<Vec<Entry>> {
        let order = self.table().map_or(0, |table| s.order_of(table));
        let switches = self.heads.and_then(|heads| heads.beside.switches());
        let by_switch = self.orders.get(order).is_some_and(|name| switches == Some(*name));
        let make = || {
            let mut all = (self.rows)(s);
            tell_apart(&mut all);
            if all.len() > SEARCHED && by_switch {
                // What is on, what is off, and what can't be either.
                all.sort_by_key(|entry| entry.switch.as_ref().map_or(2, |(_, on, _)| usize::from(!on)));
            } else if all.len() > SEARCHED && order > 0 {
                all.sort_by(|a, b| b.weight.total_cmp(&a.weight));
            }
            Rc::new(all)
        };
        let Some(table) = self.table().filter(|&table| self.kept && s.metrics.held(table).is_some()) else {
            return make();
        };
        let named = if table == Metric::AtmosChanges { &s.logged[..] } else { &[] };
        let of = || self.metrics.iter().chain(named).map(|&metric| s.metrics.held(metric));
        if let Some((from, all, was)) = s.made.borrow().get(&table)
            && from
                .iter()
                .map(Option::as_ref)
                .map(|held| held.map(Rc::as_ptr))
                .eq(of().map(|held| held.map(Rc::as_ptr)))
            && *was == order
        {
            return all.clone();
        }
        let all = make();
        let mut made = s.made.borrow_mut();
        // Those of a page that isn't open any more take room for nothing.
        made.retain(|&table, _| s.metrics.held(table).is_some());
        made.insert(table, (of().map(Option::<&_>::cloned).collect(), all.clone(), order));
        all
    }
}

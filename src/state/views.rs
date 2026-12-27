//! How the window shows the pages: the sidebar as a list or as icons, and the orders of the lists. These are settings
//! of atmosd, so every window has them, and the next one, too. Without atmosd a window goes by its own.

use std::collections::BTreeMap;

use atmos_metrics::view::{Call, Kept, Pick};

use super::AppState;

const COMPACT: &str = "atmos.compact_sidebar";
const ORDERS: &str = "atmos.list_orders";

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Views {
    /// The sidebar only has icons, also where there is room for the names.
    pub folded: bool,
    /// The lists that aren't in their usual order, by table, and which of theirs they are in.
    pub orders: BTreeMap<String, i64>,
}

impl AppState {
    /// Follows what was set elsewhere, as in another window or by a command. Says whether anything is shown in
    /// another way now.
    pub fn follow_views(&mut self) -> bool {
        let Kept { compact, orders, .. } = self.feed.frame().kept.clone();
        let read = Views { folded: compact.unwrap_or(self.views_read.folded), orders };
        if read == self.views_read || self.feed.setting(ORDERS).is_some() {
            return false;
        }
        let before = self.views.clone();
        if read.folded != self.views_read.folded {
            self.views.folded = read.folded;
        }
        if read.orders != self.views_read.orders {
            self.views.orders.clone_from(&read.orders);
        }
        self.views_read = read;
        if self.views.orders != before.orders {
            // The places that were kept are those of the order before.
            self.still.steady.clear();
        }
        self.views != before
    }

    /// Folds the sidebar to icons, or opens it again. False in a narrow window, where it is always folded.
    pub fn fold_sidebar(&mut self) -> bool {
        if self.sidebar.narrow.get() {
            return false;
        }
        self.tips.on = None;
        self.views.folded = !self.views.folded;
        self.run(&Call::set(COMPACT, self.views.folded));
        true
    }

    /// Chooses how far back the charts go.
    pub fn look_back(&mut self, span: &Pick, value: &str) {
        self.charts.hovered = None;
        self.charts.by_keys = false;
        if self.feed.picked(span) != value {
            self.run(&span.call(value));
        }
    }

    /// Which of its orders a list is in, by the key of its item. The first is the usual one.
    pub fn order_of(&self, list: &str) -> usize {
        self.views.orders.get(table(list)).map_or(0, |order| (*order).try_into().unwrap_or(0))
    }

    /// Puts a list in one of its orders.
    pub fn turn(&mut self, list: &str, order: usize) {
        let orders = &mut self.views.orders;
        orders.remove(table(list));
        if order > 0 {
            orders.insert(table(list).into(), order as i64);
        }
        let all: Vec<_> = orders.iter().map(|(table, order)| format!("{table} {order}")).collect();
        self.run(&Call::set(ORDERS, all.join(", ")));
        // The places that were kept are those of the order before.
        self.still.steady.clear();
        self.hold_rows();
    }
}

/// What a list is of, by its key.
fn table(list: &str) -> &str {
    list.strip_prefix("list ").unwrap_or(list)
}

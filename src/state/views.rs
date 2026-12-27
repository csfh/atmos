//! How the window shows the pages: the sidebar as a list or as icons, how far back the charts go, and the orders of
//! the lists. These are settings of atmosd, so every window has them, and the next one, too. Without atmosd a window
//! goes by its own.

use super::{AppState, Span};
use crate::metrics::{Feed, Metric, Value};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Views {
    /// The sidebar only has icons, also where there is room for the names.
    pub folded: bool,
    pub span: Span,
    /// The lists that aren't in their usual order, by table, and which of theirs they are in.
    pub orders: Vec<(Metric, usize)>,
}

impl Views {
    /// As atmosd has them. Those that aren't read are as in `had`.
    fn read(metrics: &Feed, had: &Views) -> Views {
        // A later Atmos may have others.
        let order = |text: &str| {
            let (table, order) = text.split_once(' ')?;
            Some((Metric::from_name(table)?, order.parse().ok()?))
        };
        let orders = |text: &str| text.split(", ").filter_map(order).collect();
        Views {
            folded: metrics.flag(Metric::AtmosCompactSidebar).unwrap_or(had.folded),
            span: metrics.text(Metric::AtmosChartSpan).and_then(Span::from_name).unwrap_or(had.span),
            orders: metrics.text(Metric::AtmosListOrders).map_or_else(|| had.orders.clone(), orders),
        }
    }
}

impl AppState {
    /// Follows what was set elsewhere, as in another window or by a command. Says whether anything is shown in
    /// another way now.
    pub fn follow_views(&mut self) -> bool {
        let read = Views::read(&self.metrics, &self.views_read);
        let had = std::mem::replace(&mut self.views_read, read);
        let (read, before) = (&self.views_read, self.views.clone());
        if read.folded != had.folded {
            self.views.folded = read.folded;
        }
        if read.span != had.span {
            self.views.span = read.span;
        }
        if read.orders != had.orders {
            self.views.orders.clone_from(&read.orders);
        }
        if self.views.orders != before.orders {
            // The places that were kept are those of the order before.
            self.still.steady.clear();
        }
        self.views != before
    }

    /// Folds the sidebar to icons, or opens it again, but not once more while the key is held. Says whether it can: in a
    /// narrow window it is always folded.
    pub fn fold_sidebar(&mut self, repeated: bool) -> bool {
        let can = !self.sidebar.narrow.get();
        if can && !repeated {
            self.tips.on = None;
            self.views.folded = !self.views.folded;
            self.metrics.set(Metric::AtmosCompactSidebar, Value::Flag(self.views.folded));
        }
        can
    }

    /// Chooses how far back the charts go.
    pub fn look_back(&mut self, span: Span) {
        self.charts.hovered = None;
        self.charts.by_keys = false;
        if self.views.span != span {
            self.views.span = span;
            self.metrics.set(Metric::AtmosChartSpan, Value::Text(span.name().into()));
        }
    }

    /// Which of its orders a list is in. The first is the usual one.
    pub fn order_of(&self, table: Metric) -> usize {
        self.views.orders.iter().find(|(of, _)| *of == table).map_or(0, |(_, order)| *order)
    }

    /// Puts a list in one of its orders.
    pub fn turn(&mut self, table: Metric, order: usize) {
        let orders = &mut self.views.orders;
        orders.retain(|(had, _)| *had != table);
        if order > 0 {
            orders.push((table, order));
        }
        let all: Vec<_> = orders.iter().map(|(table, order)| format!("{} {order}", table.name())).collect();
        self.metrics.set(Metric::AtmosListOrders, Value::Text(all.join(", ")));
        // The places that were kept are those of the order before.
        self.still.steady.clear();
        self.hold_rows();
    }
}

//! What stands over the columns of a list, which sorts it.

use std::cmp::Ordering;

use atmos_protocol::view::Heads;
use rune::tok::space;
use rune::{El, Shadow, icon, row, text};

use super::looked::place;
use super::search::{FIND, find_key};
use crate::feed::Item;
use crate::state::safe;
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{Pressed, ROW_PAD, Ringed, Ui, capital};
use crate::ui::page::entry::{AMOUNT, Beside, SWITCH_ROOM};

/// What stands over the rows of a list and the columns beside them, once it is known where these are.
/// It stays at the top of the page as long as any of the rows are there: what a switch is for is only said here.
/// Where the list `sorts`, a press on one of its orders does so.
pub(super) fn heads_row(u: &Ui, item: &Item, heads: &Heads, beside: Option<&Beside>, sorts: bool) -> El {
    let p = u.p;
    let over = Over { u, item, heads, orders: if sorts { orders(item) } else { &[] } };
    let columns = beside.map(|beside| over.columns(beside));
    let line = row().key(safe(&format!("{} heads", item.key))).w_full().px(ROW_PAD).py(space::S2).justify_between();
    let edge = Shadow { y: p.hair, color: p.t.separator, ..Shadow::default() };
    // In the round corner of a card it must not lie over the edge.
    let line = line.fill(p.t.card).radius(p.corner(radius::CONTROL));
    line.sticky_top(0.0).stuck_shadow(edge).center_y().child(over.head(&heads.rows)).children(columns)
}

fn orders(item: &Item) -> &[String] {
    item.list.as_ref().map_or(&[], |list| &list.orders)
}

/// The names over a list, with what all of them need.
struct Over<'a> {
    u: &'a Ui<'a>,
    item: &'a Item,
    heads: &'a Heads,
    orders: &'a [String],
}

impl Over<'_> {
    fn columns(&self, beside: &Beside) -> El {
        let Heads { value, amount, switches, .. } = self.heads;
        let columns = row().key("columns").gap(space::S2).center_y();
        if !amount.is_empty() {
            let columns = columns.child(self.head(value));
            if !beside.amounts {
                return columns;
            }
            let amount = row().key("amount-box").w(AMOUNT).justify_end().center_y().child(self.head(amount));
            return columns.child(amount.mr((beside.buttons - beside.reach).max(0.0)));
        }
        if switches.is_empty() {
            return columns.child(self.head(value));
        }
        // Where the values are isn't known before the rows are there, with the buttons after them.
        if value.is_empty() || beside.names == [None, None] {
            return columns.child(self.head(switches));
        }
        // From the end of the values to where the name of the switches begins, or what is before it.
        let arrow = if self.orders.contains(switches) { ARROW + ARROW_GAP + space::S1 } else { 0.0 };
        let name = rune::text::advance(switches, type_::CAPTION).ceil() + arrow;
        let between = beside.buttons + SWITCH_ROOM - name;
        let value = row().key("value-box").child(self.head(value)).mr((between - space::S2).max(0.0));
        columns.child(value).child(self.head(switches))
    }

    /// One of the names. A press on it sorts the list by that, if it can be.
    fn head(&self, words: &str) -> El {
        let (u, p, list) = (self.u, self.u.p, self.item.key.clone());
        let Some(order) = self.orders.iter().position(|name| name == words) else {
            // Whoever hears a row is told by itself.
            return text(words).key(words).font(type_::CAPTION).color(p.t.text_secondary).a11y_hidden();
        };
        let rows = self.item.list.as_ref().map_or("", |of| &of.find);
        let now = order == u.s.order_of(&list);
        let does = if now { capital(&format!("{rows} sorted by {words}")) } else { format!("Sort {rows} by {words}") };
        let key = safe(&format!("{list} order-{words}"));
        let search = find_key(&list);
        let stuck = place(u, &search) == Some(Ordering::Less);
        sorting(p, &key, words, now, words == self.heads.rows).label(does).pressed_tx(move |s, tx| {
            s.turn(&list, order);
            // As when rows change places by themselves.
            tx.instant();
            if stuck {
                // The first rows of the new order are below it, and it stays under the pointer.
                tx.scroll_key_to(search.clone(), -(FIND + p.hair));
            }
        })
    }
}

/// What shows the order beside the name of a column, and the gap between them.
const ARROW: f32 = 12.0;
const ARROW_GAP: f32 = 2.0;

/// The name of a column that a list can be sorted by. The words stand where they would without a button
/// around them, and what shows the order is on their inner side.
fn sorting(p: Paint, key: &str, words: &str, now: bool, first: bool) -> El {
    const HIGH: f32 = 24.0;
    let color = if now { p.t.text } else { p.t.text_secondary };
    let words_shown = text(words).key(words).font(type_::CAPTION).color(color).a11y_hidden();
    let arrow = icon(&icons::CHEVRON_DOWN, ARROW).key("arrow").color(color).a11y_hidden();
    // Faint, it tells the columns that can be sorted by from the others.
    let arrow = if now { arrow } else { arrow.opacity(0.4) };
    let button =
        row().key(key).h(HIGH).my(-space::S1).px(space::S1).gap(ARROW_GAP).center().radius(p.corner(radius::CONTROL));
    let button = button.role("button").focusable(true).ringed(p, key).hover(p.t.hover).press(p.t.press);
    match first {
        true => button.ml(-space::S1).children([words_shown, arrow]),
        false => button.mr(-space::S1).children([arrow, words_shown]),
    }
}

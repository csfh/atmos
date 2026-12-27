//! What stands over the columns of a list, which sorts it.

use std::cmp::Ordering;

use rune::tok::space;
use rune::{El, Shadow, icon, row, text};

use super::beside::{AMOUNT, Beside, SWITCH_ROOM};
use super::lists::{FIND, find_key, place};
use crate::metrics::Metric;
use crate::pages::{Columns, Heads};
use crate::phrases::capital;
use crate::state::safe;
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{Pressed, ROW_PAD, Ringed, Ui};

/// The orders of a list, if it has any: those of which table, what they are called, and what is in it, such as `your services`.
type Orders = (Metric, &'static [&'static str], &'static str);

/// What stands over the rows of a list and the columns beside them, once it is known where these are.
/// A press on one that the list can be sorted by does so. It stays at the top of the page as long as any of
/// the rows are there: what a switch is for is only said here.
pub(super) fn heads_row(u: &Ui, list: &str, heads: Heads, beside: Option<Beside>, orders: Option<Orders>) -> El {
    let p = u.p;
    let search = find_key(list);
    let stuck = orders.is_some() && place(u, &search) == Some(Ordering::Less);
    // Whoever hears a row is told by itself.
    let plain = |words: &str| text(words).key(words).font(type_::CAPTION).color(p.t.text_secondary).a11y_hidden();
    let head = |words: &'static str| {
        let place = orders.and_then(|(_, names, _)| names.iter().position(|name| *name == words));
        let Some(((table, _, rows), order)) = orders.zip(place) else { return plain(words) };
        let now = order == u.s.order_of(table);
        let does = if now { capital(&format!("{rows} sorted by {words}")) } else { format!("Sort {rows} by {words}") };
        let key = safe(&format!("{list} order-{words}"));
        let search = search.clone();
        sorting(p, &key, words, now, words == heads.rows).label(does).pressed_tx(move |s, tx| {
            s.turn(table, order);
            // As when programs change places by themselves.
            tx.instant();
            if stuck {
                // The first rows of the new order are below it, and it stays under the pointer.
                tx.scroll_key_to(search.clone(), -(FIND + p.hair));
            }
        })
    };
    let columns = beside.map(|beside| {
        let columns = row().key("columns").gap(space::S2).center_y();
        match heads.beside {
            Columns::Switches(what) | Columns::Value(what) => columns.child(head(what)),
            Columns::Amounts([value, _]) if !beside.amounts => columns.child(head(value)),
            Columns::Amounts([value, amount]) => {
                let amount = row().key("amount-box").w(AMOUNT).justify_end().center_y().child(head(amount));
                columns.child(head(value)).child(amount.mr((beside.buttons - beside.reach).max(0.0)))
            }
            // Where the values are isn't known before the rows are there, with the buttons after them.
            Columns::Both(_, switches) if beside.names == [None, None] => columns.child(head(switches)),
            Columns::Both(value, switches) => {
                // From the end of the values to where the name of the switches begins, or what is before it.
                let sorts = orders.is_some_and(|(_, names, _)| names.contains(&switches));
                let arrow = if sorts { ARROW + ARROW_GAP + space::S1 } else { 0.0 };
                let name = rune::text::advance(switches, type_::CAPTION).ceil() + arrow;
                let between = beside.buttons + SWITCH_ROOM - name;
                let value = row().key("value-box").child(head(value)).mr((between - space::S2).max(0.0));
                columns.child(value).child(head(switches))
            }
        }
    });
    let line = row().key(safe(&format!("{list} heads"))).w_full().px(ROW_PAD).py(space::S2).justify_between();
    let edge = Shadow { y: p.hair, color: p.t.separator, ..Shadow::default() };
    // In the round corner of a card it must not lie over the edge.
    let line = line.fill(p.t.card).radius(p.corner(radius::CONTROL));
    line.sticky_top(0.0).stuck_shadow(edge).center_y().child(head(heads.rows)).children(columns)
}

/// What shows the order beside the name of a column, and the gap between them.
const ARROW: f32 = 12.0;
const ARROW_GAP: f32 = 2.0;

/// The name of a column that a list can be sorted by. The words stand where they would without a button
/// around them, and what shows the order is on their inner side.
fn sorting(p: Paint, key: &str, words: &'static str, now: bool, first: bool) -> El {
    const HIGH: f32 = 24.0;
    let color = if now { p.t.text } else { p.t.text_secondary };
    let words_shown = text(words).key(words).font(type_::CAPTION).color(color).a11y_hidden();
    let arrow = icon(&icons::CHEVRON_DOWN, ARROW).key("arrow").color(color).a11y_hidden();
    // Faint, it tells the columns that can be sorted by from the others.
    let arrow = if now { arrow } else { arrow.opacity(0.4) };
    let button =
        row().key(key).h(HIGH).my(-space::S1).px(space::S1).gap(ARROW_GAP).center().radius(p.corner(radius::CONTROL));
    let button = button.role("button");
    let button = button.focusable(true).ringed(p, key).hover(p.t.hover).press(p.t.press);
    match first {
        true => button.ml(-space::S1).children([words_shown, arrow]),
        false => button.mr(-space::S1).children([arrow, words_shown]),
    }
}

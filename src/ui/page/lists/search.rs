//! The search field of a list, and what is said if it finds nothing.

use atmos_protocol::Shortcut;
use atmos_protocol::view::Listed;
use rune::tok::space;
use rune::{El, Key, KeyEvent, Tx, el, row};

use super::found::Search;
use crate::state::{AppState, safe};
use crate::theme::radius;
use crate::ui::kit::{
    CONTROL, Editing, LOW_ROW, Pressed, ROW_PAD, Ui, Weight, button, field, find_box, heard, key_cap, no_blank,
    note_row,
};

/// How many rows are in sight at least below the search of a list that is gone to.
const RESULTS: usize = 6;

/// How high the row with the search of a list is.
pub(super) const FIND: f32 = CONTROL + 2.0 * space::S2;

/// The key of the row with the search of a list.
pub(super) fn find_key(list: &str) -> String {
    safe(&format!("{list} find"))
}

/// The key of the room that the search of a list takes together with the first of its rows.
pub fn with_results(key: &str) -> String {
    format!("{key} with results")
}

/// The row with the field, over so many `rows` of its list, and one below it if there are none of any list.
pub(super) fn search_rows(u: &Ui, list: &Listed, search: &Search, rows: usize) -> Vec<El> {
    let Some(key) = search.list else { return Vec::new() };
    let (s, p, edit) = (u.s, u.p, u.s.form.fields.get(key));
    let (leave, clear) = (key.to_string(), key.to_string());
    let what = format!("Search {}", list.find);
    let input = field(p, s, key, &what, &format!("{what} ({})", search.of));
    let editing = typing(key);
    let input = editing.input(s, input, move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
        // Takes back the search, and with nothing left to take back leaves the field.
        match ev.key {
            Key::Escape if s.typed(&leave).is_empty() => tx.blur(),
            Key::Escape => {
                s.empty_field(&leave);
                tx.instant();
            }
            Key::Command('f') => s.search_list(Some(&leave)),
            _ => return false,
        }
        true
    });
    let count = search.sought.map(|sought| format!("{} of {}", sought.count, search.of));
    let clear = move |s: &mut AppState| s.empty_field(&clear);
    let focused = edit.is_some_and(|edit| edit.focused);
    let next = s.long.looked_at.borrow().as_deref() == Some(key);
    let keys = Shortcut::SearchList.keys();
    let input = if next { input.shortcut_hint(keys.replace(' ', "")) } else { input };
    let mut find = find_box(p, &format!("{}-box", safe(key)), edit, input, count, clear.clone());
    if next && !focused && search.typed.is_empty() {
        let caps = keys.split(" + ").map(|key| key_cap(p, key, "").key(key));
        find = find.child(row().key("keys").gap(space::S1).children(caps).a11y_hidden());
    }
    // Only as it is typed: a list of processes changes all the time.
    let said = search.sought.filter(|sought| focused && sought.query == search.query());
    let said = said.map_or(String::new(), |sought| sought.says.clone());
    // Nothing to see, only to scroll to. It is never longer than the list.
    let results = rows.min(RESULTS) as f32 * LOW_ROW + list.heads.as_ref().map_or(0.0, |_| LOW_ROW);
    let with_results = el().key(with_results(&safe(key))).absolute(0.0, 0.0).size(1.0, FIND + results).a11y_hidden();
    let find = row()
        .key(find_key(key))
        .w_full()
        .px(ROW_PAD)
        .py(space::S2)
        .gap(space::S2)
        .radius(p.corner(radius::CONTROL))
        .child(editing.menu(u, edit, find).shrink().min_w(0.0))
        .child(with_results)
        .child(heard(said));
    let nothing = search.sought.filter(|sought| sought.count == 0).map(|sought| {
        let again = button(p, &format!("{}-clear", safe(key)), "Clear search", Weight::Quiet, true);
        let again = again.pressed_tx(move |s, tx| {
            clear(s);
            tx.instant();
        });
        // Its words end where those of all rows do.
        let again = again.mr(-p.quiet_reach());
        note_row(p, "no match", &sought.says).py(space::S2).gap(space::S3).center_y().child(again)
    });
    [find].into_iter().chain(nothing).collect()
}

fn typing(key: &str) -> Editing {
    let typed = key.to_string();
    Editing::of(key, move |s: &mut AppState, tx: &mut Tx| {
        no_blank(s.field(&typed));
        // What is found is there at once, and so is its card.
        tx.instant();
    })
}

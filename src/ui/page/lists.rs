//! A list of a page, with its search and its groups.

use std::cmp::Ordering;

use rune::tok::space;
use rune::{El, Key, KeyEvent, Tx, el, row};

use super::PAGE;
use super::beside::Beside;
use super::entry::entry_rows;
use super::heads::heads_row;
use super::long_list::{heir, long_list};
use super::rooms::{FIRST, is_moot};
use super::settings::list_remark;
use crate::memory::Room;
use crate::metrics::Metric;
use crate::pages::{self, Columns, Entry, List};
use crate::phrases::{no_match, unused};
use crate::state::{AppState, safe};
use crate::theme::radius;
use crate::ui::BAR;
use crate::ui::kit::{
    self, CONTROL, Editing, LOW_ROW, Pressed, ROW_PAD, Rest, Ui, Weight, button, field, find_box, good_row, heard,
    key_cap, note_row, skeleton_items,
};

/// How many rows are in sight at least below the search of a list that is gone to.
const RESULTS: usize = 6;

pub(super) fn entries(u: &Ui, key: &str, list: &List) -> Vec<El> {
    let (s, p) = (u.s, u.p);
    // With only some of what it is made of it would say one thing first, and another right after.
    let reads = list.metrics.iter().any(|metric| u.reading(*metric));
    let all = if reads { Default::default() } else { s.steadied(key, list.entries(s)) };
    if all.is_empty() && is_moot(s, list) {
        // Also where atmosd says why.
        return Vec::new();
    }
    let mut out = if reads { still_read(u, key, list) } else { Vec::new() };
    if !reads {
        let now = list.table().map(|table| s.metrics.get(table));
        if let Some(remark) = now.and_then(|now| list_remark(s, now)) {
            out.push(note_row(p, &safe(key), &remark));
        } else if all.is_empty() {
            let row = if list.well { good_row } else { note_row };
            out.push(row(p, &safe(key), list.none));
        }
    }
    let find = list.find.filter(|_| all.len() > pages::SEARCHED);
    let with = pages::searched_with(s.active_hub, key).filter(|_| !reads);
    let with = with.map(|other| other.entries(s)).unwrap_or_default();
    // The key of the search that looks through this list. A short one has none.
    let search = if find.is_some() { Some(key) } else { list.along.filter(|_| with.len() > pages::SEARCHED) };
    // What was typed before a list became too short to search, or on the way here, finds and marks nothing.
    let typed = search.map_or("", |search| s.typed(search));
    let query = typed.trim().to_lowercase();
    let every: Vec<&Entry> = all.iter().chain(&*with).collect();
    let mut found = pages::sought_in(&every, &query);
    // Those of the other list are drawn with that.
    let hits = found.len();
    found.retain(|entry| all.as_ptr_range().contains(&std::ptr::from_ref(*entry)));
    // What a row that stands for several says doesn't count as one.
    let count = found.len();
    if query.is_empty() {
        found = pages::gathered(found);
    }
    if let Some(what) = find {
        out.extend(search_rows(
            u,
            key,
            list,
            what,
            &Search { query: &query, of: every.len(), hits, rows: found.len() },
        ));
    }
    let shown = s.long.shown.get(key).copied().unwrap_or(FIRST);
    // One or two more aren't worth a button.
    let shown = if found.len() <= shown.saturating_add(2) { found.len() } else { shown };
    // Of all, so that nothing moves sideways while searching.
    let names = list.heads.map_or([None, None], |heads| heads.beside.names());
    let beside = Beside { typed, names, ..Beside::of(p, &all) };
    let named = |find: &'static str| find.trim_start_matches("Search ");
    let orders = list.table().zip(find).map(|(table, find)| (table, list.orders, named(find)));
    out.extend(list.heads.filter(|_| !found.is_empty()).map(|heads| heads_row(u, key, heads, Some(beside), orders)));
    if all.len() <= pages::SEARCHED || all.iter().any(|entry| entry.moves) {
        out.extend((0..found.len()).flat_map(|i| entry_rows(u, key, &found, i, beside)));
    } else if shown > 0 {
        let rows = long_list(u, key, &found[..shown], beside);
        // These change places every few seconds. On their way there they would lie over each other.
        let restless = matches!(list.table(), Some(Metric::SystemProcesses | Metric::SensorsTemperature));
        out.push(if restless { rows.instant_changes() } else { rows });
    }
    let rest = if shown < found.len() {
        Some(Rest::More(heir(s, key, &found[..shown], &found[shown..])))
    } else {
        (s.long.shown.contains_key(key) && found.len() > FIRST + 2).then_some(Rest::Fewer)
    };
    // "Show all 209 system services", from "Search system services".
    let searched = list.find.unwrap_or_default().trim_start_matches("Search ").trim_start_matches("your ");
    let what = list.holds.unwrap_or(searched);
    out.extend(rest.map(|which| kit::rest(p, key, count, what, which).py(space::S1)));
    out
}

/// What stands in for the rows of a list that is still being read: as many as it had the last time.
fn still_read(u: &Ui, key: &str, list: &List) -> Vec<El> {
    let room = u.s.memory.room(u.s.active_hub, key);
    if room == Some(Room::NONE) {
        return Vec::new();
    }
    let mut out = skeleton_items(u.p, key, list.table().is_some_and(pages::marked), list.find.is_some(), room);
    if let Some(heads) = list.heads.filter(|_| room.is_none_or(|room| room.rows > 0)) {
        // Below the search, which is there if there is one row too many.
        let rows = room.map_or(out.len(), |room| room.rows);
        let above = usize::from(list.find.is_some() && rows > pages::SEARCHED + 1);
        // Where its numbers will be depends on the buttons after them.
        let beside = (!matches!(heads.beside, Columns::Amounts(_))).then(Beside::default);
        out.insert(above, heads_row(u, key, heads, beside, None));
    }
    out
}

/// How a search through a list goes.
struct Search<'a> {
    query: &'a str,
    /// How many it looks through, and how many it has found.
    of: usize,
    hits: usize,
    /// How many of those are rows of this list.
    rows: usize,
}

/// The search field of a list, and what is said if it finds nothing.
fn search_rows(u: &Ui, key: &str, list: &List, what: &'static str, search: &Search) -> Vec<El> {
    let (s, p, edit) = (u.s, u.p, u.s.form.fields.get(key));
    let (leave, clear, typed) = (key.to_string(), key.to_string(), key.to_string());
    let input = field(p, s, key, what, &format!("{what} ({})", search.of));
    let editing = Editing::of(key, move |s: &mut AppState, tx: &mut Tx| {
        crate::ui::kit::no_blank(s.field(&typed));
        // What is found is there at once, and so is its card.
        tx.instant();
    });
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
    let count = (!search.query.is_empty()).then(|| format!("{} of {}", search.hits, search.of));
    let clear = move |s: &mut AppState| s.empty_field(&clear);
    let focused = edit.is_some_and(|edit| edit.focused);
    let next = s.long.looked_at.borrow().as_deref() == Some(key);
    let input = if next { input.shortcut_hint("Ctrl+F") } else { input };
    let mut find = find_box(p, &format!("{}-box", safe(key)), edit, input, count, clear.clone());
    if next && !focused && s.typed(key).is_empty() {
        let caps = ["Ctrl", "F"].map(|key| key_cap(p, key, "").key(key));
        find = find.child(row().key("keys").gap(space::S1).children(caps).a11y_hidden());
    }
    let find = editing.menu(u, edit, find);
    // Who looks for keys mostly wants to know whether they are free.
    let keys = pages::combination(s.typed(key)).filter(|_| list.table() == Some(Metric::KeysShortcuts));
    let none = keys.map_or_else(|| no_match(s.typed(key)), |keys| unused(&keys));
    let said = match search.hits {
        // Only as it is typed: a list of processes changes all the time.
        _ if !focused || search.query.is_empty() => String::new(),
        0 => none.clone(),
        1 => "1 result".into(),
        n => format!("{n} results"),
    };
    // Nothing to see, only to scroll to. It is never longer than the list.
    let results = search.rows.min(RESULTS) as f32 * LOW_ROW + list.heads.map_or(0.0, |_| LOW_ROW);
    let with_results = el().key(with_results(&safe(key))).absolute(0.0, 0.0).size(1.0, FIND + results).a11y_hidden();
    let find = row()
        .key(find_key(key))
        .w_full()
        .px(ROW_PAD)
        .py(space::S2)
        .gap(space::S2)
        .radius(p.corner(radius::CONTROL))
        .child(find.shrink().min_w(0.0))
        .child(with_results)
        .child(heard(said));
    let nothing = (search.hits == 0).then(|| {
        let again = button(p, "clear-search", "Clear search", Weight::Quiet, true).pressed_tx(move |s, tx| {
            clear(s);
            tx.instant();
        });
        // Its words end where those of all rows do.
        let again = again.mr(-p.quiet_reach());
        note_row(p, "no match", &none).py(space::S2).gap(space::S3).center_y().child(again)
    });
    [find].into_iter().chain(nothing).collect()
}

/// How high the heading of a group of rows is, with more room above it than below.
pub(super) const HEADING: f32 = 40.0;

/// How high the row with the search of a list is.
pub(super) const FIND: f32 = CONTROL + 2.0 * space::S2;

/// The key of the row with the search of a list.
pub(super) fn find_key(list: &str) -> String {
    safe(&format!("{list} find"))
}

/// The long list that Ctrl+F searches: the first whose search is in the window, or else the one whose rows
/// are, which begins above it. The view runs again only when one of them comes or goes.
pub(super) fn looked_at(u: &Ui) -> Option<String> {
    let mut all: Vec<String> = u.s.long_lists().collect();
    if all.len() < 2 {
        return all.pop();
    }
    let places: Vec<_> = all.iter().map(|list| place(u, &find_key(list))).collect();
    let seen = places.iter().position(|place| *place == Some(Ordering::Equal));
    let at = seen.or_else(|| places.iter().rposition(|place| *place == Some(Ordering::Less)));
    Some(all.swap_remove(at.unwrap_or(0)))
}

/// Whether the middle of what has this key is above the part of the page that shows, in it or below it.
pub(super) fn place(u: &Ui, key: &str) -> Option<Ordering> {
    let [_, above, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, PAGE]);
    u.cx.window_layout_with(key, move |[_, y, _, h]| match y + h / 2.0 - above {
        middle if middle < BAR => Ordering::Less,
        middle if middle < window => Ordering::Equal,
        _ => Ordering::Greater,
    })
}

/// The key of the room that the search of a list takes together with the first of its rows.
pub fn with_results(key: &str) -> String {
    format!("{key} with results")
}

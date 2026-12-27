//! The rows of a long list, of which only those near the window are built.

use std::ops::Range;
use std::rc::Rc;

use rune::{El, col, el};

use super::PAGE;
use super::beside::Beside;
use super::entry_rows::entry_rows;
use super::lists::HEADING;
use crate::pages::Entry;
use crate::state::{AppState, page_key};
use crate::ui::kit::{LOW_ROW, TALL_ROW, Ui, safe, separator};

/// How high the rows of an entry are, lines between them included. None if that takes measuring.
pub(super) fn height(entry: &Entry, hair: f32) -> Option<f32> {
    if entry.heads {
        return Some(HEADING);
    }
    let wraps = entry.explains || entry.alert && entry.value.is_empty();
    let reason = wraps && !entry.detail.is_empty();
    let picks = entry.settings() as f32 * (LOW_ROW + hair);
    (!reason).then_some(picks + if entry.detail.is_empty() { LOW_ROW } else { TALL_ROW })
}

/// How far beyond the window the rows of a long list are built, so that they are there before they
/// are seen.
const BEYOND: f32 = 600.0;

/// The rows that are built change this many at a time, not with each one scrolled past.
const STEP: usize = 10;

/// Which rows to build of a list that starts at `y` in a window this high. `tops` says where each
/// starts in the list, and where one after the last would.
fn near(tops: &[f32], y: f32, window: f32) -> Range<usize> {
    let count = tops.len() - 1;
    let first = tops.partition_point(|top| *top < -y - BEYOND) / STEP * STEP;
    let last = tops.partition_point(|top| *top < -y + window + BEYOND).next_multiple_of(STEP);
    // With the list out of reach, its nearest rows stay.
    first.min(count - STEP)..last.clamp(STEP, count)
}

/// The rows that may have the focus, which would be lost with its row.
pub(super) fn held(s: &AppState, list: &str, entries: &[&Entry]) -> Range<usize> {
    /// Tab must find the next row that takes the focus, too.
    const AROUND: usize = 5;
    let key = s.focus.key.as_deref().unwrap_or_default();
    let within = key.strip_prefix(&safe(list)).and_then(|rest| rest.strip_prefix(' '));
    let has =
        |entry: &&Entry| within?.strip_prefix(&safe(&entry.key)).filter(|rest| rest.starts_with(' ')).map(str::len);
    // Of two names that both begin it, the longer one is meant.
    let found = entries.iter().enumerate().filter_map(|(i, entry)| Some((has(entry)?, i))).min();
    let rows = match found {
        Some((_, i)) => i.saturating_sub(AROUND)..i + AROUND + 1,
        None => s.long.built.get(list).cloned().unwrap_or(0..0),
    };
    rows.start.min(entries.len())..rows.end.min(entries.len())
}

/// The entries as rows, however many there are. Of more than fit a few screens only those near the
/// window and the focus are built, with room for the others, so the page is as long as ever.
pub(super) fn long_list(u: &Ui, key: &str, entries: &[&Entry], beside: Beside) -> El {
    /// This many are simply built.
    const FEW: usize = 60;

    let p = u.p;
    let count = entries.len();
    let list_key = safe(&format!("{key} rows"));
    let mut tops = vec![0.0];
    if count > FEW {
        for entry in entries {
            let Some(height) = height(entry, p.hair) else { break };
            tops.push(tops[tops.len() - 1] + height + p.hair);
        }
    }
    let windowed = tops.len() == count + 1;
    let tops: Rc<[f32]> = tops.into();
    let [_, above, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, PAGE]);
    // The second is for a focus that is far from the window.
    let mut runs = [0..count, 0..0];
    if windowed {
        // Asked for here, it is right in the very frame that scrolls.
        let tops = tops.clone();
        let seen = u.cx.window_layout_with(&list_key, move |[_, y, _, _]| near(&tops, y - above, window));
        let (seen, held) = (seen.unwrap_or(0..FEW), held(u.s, key, entries));
        runs = if held.is_empty() {
            [seen, held]
        } else if held.end < seen.start {
            [held, seen]
        } else if seen.end < held.start {
            [seen, held]
        } else {
            [seen.start.min(held.start)..seen.end.max(held.end), 0..0]
        };
    }

    let mut list = col().key(list_key).w_full();
    let room = |key: &str, h: f32| el().key(key).w_full().h(h).a11y_hidden();
    let mut at = 0;
    for run in runs.into_iter().filter(|run| !run.is_empty()) {
        if run.start > at {
            let gap = tops[run.start] - p.hair - tops[at];
            list = match at {
                0 => list.child(room("above", gap)),
                _ => list.child(separator(p, "line between")).child(room("between", gap)),
            };
        }
        at = run.end;
        for i in run {
            for (j, row) in entry_rows(u, key, entries, i, beside).into_iter().enumerate() {
                if i + j > 0 {
                    list = list.child(separator(p, &safe(&format!("{} line {j}", entries[i].key))));
                }
                list = list.child(row);
            }
        }
    }
    if at < count {
        list = list.child(separator(p, "line")).child(room("below", tops[count] - p.hair - tops[at]));
    }
    if !windowed {
        return list;
    }
    let (key, zoom) = (key.to_string(), u.zoom);
    list.on_drawn_layout_tx(move |s: &mut AppState, [_, y, _, _], tx| {
        s.long.in_view.insert(key.clone(), near(&tops, y / zoom, window));
        // For when the focus moves. The view knows by itself.
        tx.live_only();
    })
}

/// What gets the focus when something goes that has it, such as an entry that is removed: the next
/// entry `after` it that can take it, or the one `before`. Without any it is the page, or else Tab would
/// start over.
pub(super) fn heir(s: &AppState, list: &str, before: &[&Entry], after: &[&Entry]) -> String {
    let next = after.iter().find(|entry| entry.pressable());
    match next.or_else(|| before.iter().rfind(|entry| entry.pressable())) {
        Some(entry) => safe(&format!("{list} {}", entry.key)),
        None => page_key(s.active_hub),
    }
}

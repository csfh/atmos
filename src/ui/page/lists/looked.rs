//! Which of the long lists of a page is looked at.

use std::cmp::Ordering;

use super::search::find_key;
use crate::ui::BAR;
use crate::ui::kit::Ui;
use crate::ui::page::PAGE;

/// The long list that Ctrl+F searches: the first whose search is in the window, or else the one whose rows
/// are, which begins above it. The view runs again only when one of them comes or goes.
pub(in crate::ui::page) fn looked_at(u: &Ui) -> Option<String> {
    let all: Vec<&str> = u.s.long_lists().collect();
    if all.len() < 2 {
        return all.first().map(ToString::to_string);
    }
    let places: Vec<_> = all.iter().map(|list| place(u, &find_key(list))).collect();
    let seen = places.iter().position(|place| *place == Some(Ordering::Equal));
    let at = seen.or_else(|| places.iter().rposition(|place| *place == Some(Ordering::Less)));
    Some(all[at.unwrap_or(0)].into())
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

//! What the search in the sidebar found.

use atmos_protocol::Hub;
use atmos_protocol::view::Result;
use rune::tok::space;
use rune::{Color, El, col, text};

use super::field::clear_search;
use super::group_label;
use super::result::{found_item, found_page};
use crate::state::{AppState, result_key};
use crate::theme::type_;
use crate::ui::icons;
use crate::ui::kit::{self, Pressed, Ui, pointable};

/// What a result has beside its words: its icon and the space around both.
const BESIDE: f32 = 4.0 * space::S2 + 16.0 + 10.0;

/// What was found, in groups, or that nothing was.
pub(super) fn all(u: &Ui, list: El, width: f32) -> El {
    let (s, found) = (u.s, u.s.feed.found());
    let rows = s.found().iter().enumerate().map(|(i, result)| {
        let on = i == s.highlighted();
        (result.group.as_str(), row(u, result, on, width - BESIDE))
    });
    // The groups stand in the order of what was found, as the arrow keys go by that.
    let mut groups: Vec<(&str, Vec<El>)> = Vec::new();
    for (name, row) in rows {
        match groups.iter_mut().find(|(group, _)| *group == name) {
            Some((_, rows)) => rows.push(row),
            None => groups.push((name, vec![row])),
        }
    }
    let group = |(name, rows): (&str, Vec<El>)| {
        let group = col().key(format!("found {name}")).role("group").label(name).w_full().gap(1.0);
        group.child(group_label(u.p, name).a11y_hidden()).children(rows)
    };
    let more = || {
        let words = text(found.more.as_str()).key("many").font(type_::CAPTION).color(u.p.t.text_secondary);
        words.mx(space::S2).wrap().a11y_hidden()
    };
    list.children((!found.none.is_empty()).then(|| nothing(u, width)))
        .role("listbox")
        .label("Search results")
        .gap(14.0)
        .children(groups.into_iter().map(group))
        .children((!found.more.is_empty()).then(more))
        // Only heard: whoever sees the list needs no count.
        .child(kit::heard(found.says.clone()))
}

/// A result, which is highlighted if it is `on`. Its words have this much `room`.
fn row(u: &Ui, result: &Result, on: bool, room: f32) -> El {
    let page = Hub::from_slug(&result.page).filter(|_| result.place.key.is_empty());
    let row = match page {
        Some(hub) => found_page(u, hub, result.why.as_ref(), room),
        None => found_item(u, result, room),
    };
    // The keyboard stays in the search field. The arrows and the pointer move one highlight.
    let row = row
        .role("option")
        .focusable(false)
        .focus_selected(on)
        .fill(if on { u.p.selected } else { Color::TRANSPARENT })
        .hover(Color::TRANSPARENT);
    pointable(row, |s| &mut s.search.row, result_key(result))
}

/// That nothing was found, and what to do then.
fn nothing(u: &Ui, width: f32) -> El {
    let (p, found) = (u.p, u.s.feed.found());
    let why = if found.free { format!("{}.", found.none) } else { format!("{}. Try another word.", found.none) };
    let words = kit::empty(p, &icons::SEARCH, "No results", &why, width - 4.0 * space::S2 - p.hair).a11y_hidden();
    // What there is on this machine is only now being read, and mostly there in a moment.
    let words = words.enter_delay(if found.reading { 0.4 } else { 0.0 });
    let instead = found.instead.as_ref().map(|instead| {
        let own = instead.clone();
        kit::button(p, "search-packages", &instead.label, kit::Weight::Plain, true)
            .pressed(move |s: &mut AppState| s.go(&own))
    });
    let again = kit::button(p, "search-again", "Clear search", kit::Weight::Quiet, true).pressed(clear_search);
    let ways = col().key("ways").items_center().gap(space::S1).children(instead).child(again);
    let nothing = col().key("no-match").w_full().items_center().px(space::S2).py(space::S6).gap(space::S3);
    nothing.child(words).child(ways)
}

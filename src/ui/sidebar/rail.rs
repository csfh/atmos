//! The sidebar folded to icons.

use atmos_protocol::Shortcut;
use rune::tok::space;
use rune::{El, Side, icon, row};

use crate::state::AppState;
use crate::theme::{Paint, radius};
use crate::ui::kit::{Pressed, Ringed, Ui, tipped, tipped_with};
use crate::ui::{BAR, icons};

/// A row with only an icon.
pub(super) fn rail_button(p: Paint, key: &str, label: &str, active: bool) -> El {
    let button = row()
        .key(key)
        .h(34.0)
        .w_full()
        .center()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(label)
        .focusable(true)
        .ringed(p, key)
        .press(p.t.press);
    if active { button.fill(p.selected) } else { button.hover(p.t.hover) }
}

/// Names a button beside it: below, the name would cover the next one.
pub(super) fn named(u: &Ui, button: El, key: &str, name: &str) -> El {
    tipped(u, button, key, name, (Side::Right, 0.0))
}

/// What opens the search, for which the sidebar unfolds.
pub(super) fn search_button(u: &Ui) -> El {
    const KEY: &str = "search-open";
    const WORDS: &str = "Search settings";
    let p = u.p;
    let glyph = icon(&icons::SEARCH, 18.0).key("icon").color(p.t.text_secondary).group_color(p.t.text);
    let button = rail_button(p, KEY, WORDS, false);
    let button = tipped_with(u, button, KEY, WORDS, Shortcut::Search.keys(), (Side::Right, 0.0));
    let button = button.pressed(AppState::open_search).child(glyph);
    row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(button)
}

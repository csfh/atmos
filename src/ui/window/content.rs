//! The sidebar and the open page beside each other.

use std::time::{SystemTime, UNIX_EPOCH};

use rune::{Color, El, col, el, row};

use super::Layout;
use crate::state::{AppState, Overlay};
use crate::ui::focus::landing;
use crate::ui::kit::{self, Ui};
use crate::ui::sidebar::sidebar;
use crate::ui::titlebar::titlebar;
use crate::ui::{LEAST, OVER, RAIL, SIDEBAR, overlay, page};

pub(super) fn beside_each_other(u: &Ui, room: Layout) -> El {
    let p = u.p;
    let width = if room.folded { RAIL } else { SIDEBAR };
    let beside = width + p.hair;
    let page = content(u, room.hidden);
    let sidebar = match room.over {
        true => el().key("sidebar-place").w(RAIL).h_full().fill(p.sidebar).a11y_hidden(),
        false => sidebar(u, width),
    };
    row()
        .key("window-row")
        .w_full()
        .h_full()
        .child(sidebar)
        .child(el().key("sidebar-edge").w(p.hair).h_full().fill(p.t.separator).a11y_hidden())
        .child(u.s.scroll.across.holds(page, beside, (room.hidden > 0.0).then_some(LEAST.0 - beside)))
}

/// The open page with what is above and below it.
fn content(u: &Ui, hidden: f32) -> El {
    let s = u.s;
    let page = page::page(u);
    if let Some(Overlay::Dialog(dialog)) = &s.overlay {
        overlay::dialog(u, dialog);
    }
    let area = col().key("page-area").grow(1.0).min_h(0.0).w_full();
    let area = area.children(landing(u)).child(page).children(overlay::toasts(u, hidden));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
    // A page that is opened is there at once, with its path above it, and not part by part.
    let opens = s.titled.is_some_and(|last| last != s.active_hub);
    let content = col().key("content");
    let content = if opens { content.instant_changes() } else { content };
    content
        .h_full()
        .child(titlebar(u))
        .child(kit::hairline(u.p, "titlebar-edge"))
        .child(overlay::gone(u))
        .child(area)
        .child(overlay::trials(u, now, hidden))
}

/// The full sidebar over the page, for a search.
pub(super) fn search_over(u: &Ui, width: f32) -> [El; 2] {
    let p = u.p;
    let away = kit::scrim("search-scrim", Color::TRANSPARENT).on_press(AppState::clear_search);
    let bar = sidebar(u, OVER.min(width.max(SIDEBAR))).absolute(0.0, 0.0).border(p.hair, p.t.separator);
    [away, bar.shadow(4.0, 24.0, Color::BLACK.alpha(if p.dark { 0.4 } else { 0.16 }))]
}

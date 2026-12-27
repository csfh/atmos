//! How the window is laid out for its size.

use atmos_protocol::Hub;
use rune::tok::space;
use rune::{Curve, Cx, El};

use crate::state::AppState;
use crate::ui::{FOLD, LEAST, RAIL, SIDEBAR, charts, page};

/// How wide this page is in a window of this width, whose sidebar is `folded` or not, with lines as thick as `hair`.
/// It is worked out rather than measured: Rune builds a view again only twice for what it measures, so when the text
/// size, the sidebar and the page each waited for the one before, the page kept what suited the last size.
pub fn page_width(hub: Hub, window: f32, folded: bool, hair: f32) -> f32 {
    let sidebar = if folded || window < FOLD { RAIL } else { SIDEBAR };
    let room = window.max(LEAST.0) - sidebar - hair - 2.0 * space::S6;
    // Lines of text are read best when they aren't long. Charts are looked at beside each other.
    if hub == Hub::Monitor && room >= charts::PAIRED { room.min(page::WIDE) } else { room.min(page::PAGE) }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    /// As it was measured. None before the first frame.
    pub(super) size: Option<(f32, f32)>,
    /// As large as asked for, as long as that leaves a page enough room.
    pub(super) zoom: f32,
    /// How wide it is in the sizes that everything is laid out in.
    pub(super) width: f32,
    /// How much of it is out of sight.
    pub(super) hidden: f32,
    /// The sidebar shows only icons.
    pub(super) folded: bool,
    /// Searching needs the full sidebar. Where it is folded it opens over the page for as long as it
    /// is in use: beside the page it would leave it no room, and lay it out again.
    pub(super) over: bool,
}

impl Layout {
    pub(super) fn of(s: &AppState, cx: &Cx<AppState>) -> Layout {
        let size = cx.layout_with("atmos", |[_, _, w, h]| (w, h));
        let fits = size.map_or(1.0, |(w, h)| (w / LEAST.0).min(h / LEAST.1).max(1.0));
        let zoom = s.desktop.zoom().min(fits);
        let width = size.map_or(f32::MAX, |(w, _)| w / zoom);
        let folded = width < FOLD || s.views.folded;
        let searching = s.search.open || !s.search.query.is_empty();
        let hidden = size.map_or(0.0, |_| (LEAST.0 - width).max(0.0));
        Layout { size, zoom, width, hidden, folded, over: folded && searching }
    }
}

/// Lays it out in a window as much smaller as everything is then drawn larger, about the middle.
pub(super) fn zoomed(all: El, room: Layout) -> El {
    match room.size {
        Some((w, h)) if room.zoom != 1.0 => {
            let (inner_w, inner_h) = (w / room.zoom, h / room.zoom);
            all.size(inner_w, inner_h)
                .absolute((w - inner_w) / 2.0, (h - inner_h) / 2.0)
                .scale(room.zoom)
                .scale_motion(Curve::Instant)
        }
        _ => all.w_full().h_full(),
    }
}

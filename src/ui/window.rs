//! The window as a whole: the sidebar, the page, and what lies over them.

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::tok::space;
use rune::{Color, Curve, Cx, El, Key, KeyEvent, Phase, PointerButton, PointerEvent, Tx, col, el, row};

use super::focus::{fetch, first_control, landing, note_arrival, note_tab};
use super::kit::{self, Ui};
use super::sidebar::sidebar;
use super::titlebar::titlebar;
use super::{FOLD, LEAST, OVER, RAIL, SIDEBAR, charts, overlay, page};
use crate::hub::Hub;
use crate::metrics::Metric;
use crate::state::{AppState, Overlay, Ringed};
use crate::theme::Paint;

/// How wide this page is in a window of this width, whose sidebar is `folded` or not, with lines as thick as `hair`. It is worked out rather
/// than measured: Rune builds a view again only twice for what it measures, so when the text size, the
/// sidebar and the page each waited for the one before, the page kept what suited the last size.
pub fn page_width(hub: Hub, window: f32, folded: bool, hair: f32) -> f32 {
    let sidebar = if folded || window < FOLD { RAIL } else { SIDEBAR };
    let room = window.max(LEAST.0) - sidebar - hair - 2.0 * space::S6;
    // Lines of text are read best when they aren't long. Charts are looked at beside each other.
    if hub == Hub::Monitor && room >= charts::PAIRED { room.min(page::WIDE) } else { room.min(page::PAGE) }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.reduced_motion(s.metrics.flag(Metric::AccessibilityReduceMotion) == Some(true));
    let high = s.metrics.flag(Metric::AccessibilityHighContrast) == Some(true);
    let room = cx.layout_with("atmos", |[_, _, w, h]| (w, h));
    // As large as asked for, as long as that leaves a page enough room.
    let fits = room.map_or(1.0, |(w, h)| (w / LEAST.0).min(h / LEAST.1).max(1.0));
    let zoom = s.zoom().min(fits);
    let mut p = Paint::new(s.palette(), high, cx.env().scale * zoom).rounded(s.rounding());
    p.ringed = match (&s.arrival.ringed, &s.overlay) {
        // What a dialog or a menu was opened with gets the focus back from it. Meanwhile a dialog that only
        // asks has it on its first button, and fields and options show that by themselves.
        (Some(_), Some(Overlay::Menu(_))) => None,
        (Some(_), Some(Overlay::Dialog(dialog))) => dialog.fields.is_empty().then(|| kit::named(overlay::CANCEL)),
        (Some(Ringed::Control(key)), _) => Some(kit::named(key)),
        (Some(Ringed::In(row, _)), _) => {
            let shown = |key: &str| cx.layout_with(key, |_| ()).is_some();
            first_control(s, row, shown).map(|key| kit::named(&key))
        }
        (None, _) => None,
    };
    // Searching needs the full sidebar. Where it is folded it opens over the page for as long as it
    // is in use: beside the page it would leave it no room, and lay it out again.
    let searching = s.search.open || !s.search.query.is_empty();
    let width = room.map_or(f32::MAX, |(w, _)| w / zoom);
    s.sidebar.narrow.set(width < FOLD);
    // How much of it is out of sight.
    let hidden = room.map_or(0.0, |_| (LEAST.0 - width).max(0.0));
    let folded = width < FOLD || s.views.folded;
    let over = folded && searching;
    let u = Ui {
        s,
        p,
        cx,
        zoom,
        page: page_width(s.active_hub, width, folded, p.hair),
        layer: RefCell::default(),
        top: RefCell::default(),
        lines: RefCell::default(),
    };

    s.metrics.turn_to(s.active_hub);
    let page = page::page(&u);
    if let Some(Overlay::Dialog(dialog)) = &s.overlay {
        overlay::dialog(&u, dialog);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
    // A page that is opened is there at once, with its path above it, and not part by part.
    let opens = s.titled.is_some_and(|last| last != s.active_hub);
    let content = col().key("content");
    let content = if opens { content.instant_changes() } else { content };
    let content = content
        .h_full()
        .child(titlebar(&u))
        .child(hairline(p, "titlebar-edge"))
        .child(overlay::gone(&u))
        .child(
            col()
                .key("page-area")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .children(landing(&u))
                .child(page)
                .children(overlay::toasts(&u, hidden)),
        )
        .child(overlay::trials(&u, now, hidden));
    let beside = if folded { RAIL } else { SIDEBAR } + p.hair;
    let window = row()
        .key("window-row")
        .w_full()
        .h_full()
        .child(if over {
            el().key("sidebar-place").w(RAIL).h_full().fill(p.sidebar).a11y_hidden()
        } else {
            sidebar(&u, if folded { RAIL } else { SIDEBAR })
        })
        .child(el().key("sidebar-edge").w(p.hair).h_full().fill(p.t.separator).a11y_hidden())
        .child(s.scroll.across.holds(content, beside, (hidden > 0.0).then_some(LEAST.0 - beside)));
    let opened = over.then(|| {
        let away = kit::scrim("search-scrim", Color::TRANSPARENT).on_press(AppState::clear_search);
        let bar = sidebar(&u, OVER.min(width.max(SIDEBAR))).absolute(0.0, 0.0).border(p.hair, p.t.separator);
        [away, bar.shadow(4.0, 24.0, Color::BLACK.alpha(if p.dark { 0.4 } else { 0.16 }))]
    });
    let point = kit::context_menu(&u);
    let zoomed = el()
        .key("atmos-window")
        .child(window)
        .children((hidden > 0.0).then(|| s.scroll.across.bar(p)))
        .children(opened.into_iter().flatten())
        .children(u.layer.into_inner())
        .children(point)
        .children(u.top.into_inner())
        .children(fetch(s));
    // A window that changes its size is at once as it is then. Faded, the sidebar and the folded one would
    // be seen through each other.
    s.room.set(room);
    s.scroll.width.set(room.map(|_| u.page));
    let resized = s.room_before.is_some_and(|before| Some(before) != room);
    let zoomed = if resized { zoomed.instant_changes() } else { zoomed };
    // Laid out in a window as much smaller as everything is then drawn larger, about the middle.
    let zoomed = match room {
        Some((w, h)) if zoom != 1.0 => {
            let (inner_w, inner_h) = (w / zoom, h / zoom);
            zoomed
                .size(inner_w, inner_h)
                .absolute((w - inner_w) / 2.0, (h - inner_h) / 2.0)
                .scale(zoom)
                .scale_motion(Curve::Instant)
        }
        _ => zoomed.w_full().h_full(),
    };
    let root = el().key("atmos");
    // The pointer takes over from the keyboard, as in menus.
    let taken_over = |s: &mut AppState, at: PointerEvent, _: &mut Tx| {
        s.stir((at.window_x, at.window_y));
        s.arrival.ringed = None;
        s.toasts.reached = false;
        s.still.reached = None;
        s.hold_rows();
        s.close_reading();
    };
    let root = if s.charts.by_keys || s.toasts.reached || s.still.reached.is_some() || s.arrival.ringed.is_some() {
        root.on_pointer_move_local(taken_over)
    } else {
        root.on_pointer_move_local(|s: &mut AppState, at: PointerEvent, tx: &mut Tx| {
            let first = s.still.stirred.get().is_none();
            if s.stir((at.window_x, at.window_y)) && first {
                s.hold_rows();
            }
            // Nothing looks different for it.
            tx.live_only();
        })
    };
    root.role("window")
        .on_key(note_tab)
        .on_key_up(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            // The keyboard has gone on to the page, which must not stay covered.
            let left = |key: &str| !(key == "search" || key == "clear" || key.starts_with("nav-"));
            if over && ev.key == Key::Tab && tx.focused().is_some_and(left) {
                s.clear_search();
            }
            note_arrival(s, ev, tx)
        })
        // The buttons at the side of a mouse.
        .pointer_buttons([PointerButton::Back, PointerButton::Forward])
        .on_drag(|s: &mut AppState, drag, tx| {
            if drag.phase == Phase::Down {
                match tx.button() {
                    PointerButton::Back => s.go_back(false),
                    PointerButton::Forward => s.go_back(true),
                    _ => {}
                }
            }
        })
        .fill(p.t.bg)
        .w_full()
        .h_full()
        // Much of what the pages start goes on in a terminal, and has changed things by now.
        .on_window_focus(|s: &mut AppState, here, _| {
            s.away = !here;
            if here {
                s.metrics.refresh();
            } else {
                s.settle_nudge();
            }
        })
        .child(zoomed)
}

pub(super) fn hairline(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).w_full().fill(p.t.separator).a11y_hidden()
}

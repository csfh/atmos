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

/// How the window is laid out for its size.
#[derive(Clone, Copy)]
struct Room {
    /// As it was measured. None before the first frame.
    size: Option<(f32, f32)>,
    /// As large as asked for, as long as that leaves a page enough room.
    zoom: f32,
    /// How wide it is in the sizes that everything is laid out in.
    width: f32,
    /// How much of it is out of sight.
    hidden: f32,
    /// The sidebar shows only icons.
    folded: bool,
    /// Searching needs the full sidebar. Where it is folded it opens over the page for as long as it
    /// is in use: beside the page it would leave it no room, and lay it out again.
    over: bool,
}

impl Room {
    fn of(s: &AppState, cx: &Cx<AppState>) -> Room {
        let size = cx.layout_with("atmos", |[_, _, w, h]| (w, h));
        let fits = size.map_or(1.0, |(w, h)| (w / LEAST.0).min(h / LEAST.1).max(1.0));
        let zoom = s.zoom().min(fits);
        let width = size.map_or(f32::MAX, |(w, _)| w / zoom);
        let folded = width < FOLD || s.views.folded;
        let searching = s.search.open || !s.search.query.is_empty();
        let hidden = size.map_or(0.0, |_| (LEAST.0 - width).max(0.0));
        Room { size, zoom, width, hidden, folded, over: folded && searching }
    }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.reduced_motion(s.metrics.flag(Metric::AccessibilityReduceMotion) == Some(true));
    let high = s.metrics.flag(Metric::AccessibilityHighContrast) == Some(true);
    let room = Room::of(s, cx);
    let mut p = Paint::new(s.palette(), high, cx.env().scale * room.zoom).rounded(s.rounding());
    p.ringed = ringed(s, cx);
    s.sidebar.narrow.set(room.width < FOLD);
    let u = Ui {
        s,
        p,
        cx,
        zoom: room.zoom,
        page: page_width(s.active_hub, room.width, room.folded, p.hair),
        layer: RefCell::default(),
        top: RefCell::default(),
        lines: RefCell::default(),
    };

    s.metrics.turn_to(s.active_hub);
    let window = beside_each_other(&u, room);
    let opened = room.over.then(|| search_over(&u, room.width));
    let point = kit::context_menu(&u);
    s.scroll.width.set(room.size.map(|_| u.page));
    let all = el()
        .key("atmos-window")
        .child(window)
        .children((room.hidden > 0.0).then(|| s.scroll.across.bar(p)))
        .children(opened.into_iter().flatten())
        .children(u.layer.into_inner())
        .children(point)
        .children(u.top.into_inner())
        .children(fetch(s));
    // A window that changes its size is at once as it is then. Faded, the sidebar and the folded one would
    // be seen through each other.
    let resized = s.room_before.is_some_and(|before| Some(before) != room.size);
    let all = if resized { all.instant_changes() } else { all };
    s.room.set(room.size);
    root(s, room.over).fill(p.t.bg).w_full().h_full().child(zoomed(all, room))
}

/// The key of what shows that it has the focus.
fn ringed(s: &AppState, cx: &Cx<AppState>) -> Option<u64> {
    let ringed = s.arrival.ringed.as_ref()?;
    match (&s.overlay, ringed) {
        // What a dialog or a menu was opened with gets the focus back from it. Meanwhile a dialog that only
        // asks has it on its first button, and fields and options show that by themselves.
        (Some(Overlay::Menu(_)), _) => None,
        (Some(Overlay::Dialog(dialog)), _) => dialog.fields.is_empty().then(|| kit::named(overlay::CANCEL)),
        (None, Ringed::Control(key)) => Some(kit::named(key)),
        (None, Ringed::In(row, _)) => {
            let shown = |key: &str| cx.layout_with(key, |_| ()).is_some();
            first_control(s, row, shown).map(|key| kit::named(&key))
        }
    }
}

/// The sidebar and the open page.
fn beside_each_other(u: &Ui, room: Room) -> El {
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
        .child(hairline(u.p, "titlebar-edge"))
        .child(overlay::gone(u))
        .child(area)
        .child(overlay::trials(u, now, hidden))
}

/// The full sidebar over the page, for a search.
fn search_over(u: &Ui, width: f32) -> [El; 2] {
    let p = u.p;
    let away = kit::scrim("search-scrim", Color::TRANSPARENT).on_press(AppState::clear_search);
    let bar = sidebar(u, OVER.min(width.max(SIDEBAR))).absolute(0.0, 0.0).border(p.hair, p.t.separator);
    [away, bar.shadow(4.0, 24.0, Color::BLACK.alpha(if p.dark { 0.4 } else { 0.16 }))]
}

/// Lays it out in a window as much smaller as everything is then drawn larger, about the middle.
fn zoomed(all: El, room: Room) -> El {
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

/// What hears of all that happens in the window. `over` is whether the sidebar is over the page.
fn root(s: &AppState, over: bool) -> El {
    // The pointer takes over from the keyboard, as in menus.
    let keyboard = s.charts.by_keys || s.toasts.reached || s.still.reached.is_some() || s.arrival.ringed.is_some();
    let root = el().key("atmos").role("window");
    let root = if keyboard { root.on_pointer_move_local(take_over) } else { root.on_pointer_move_local(stir) };
    root.on_key(note_tab)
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
        // Much of what the pages start goes on in a terminal, and has changed things by now.
        .on_window_focus(|s: &mut AppState, here, _| {
            s.away = !here;
            if here {
                s.metrics.refresh();
            } else {
                s.settle_nudge();
            }
        })
}

fn take_over(s: &mut AppState, at: PointerEvent, _: &mut Tx) {
    s.stir((at.window_x, at.window_y));
    s.arrival.ringed = None;
    s.toasts.reached = false;
    s.still.reached = None;
    s.hold_rows();
    s.close_reading();
}

fn stir(s: &mut AppState, at: PointerEvent, tx: &mut Tx) {
    let first = s.still.stirred.get().is_none();
    if s.stir((at.window_x, at.window_y)) && first {
        s.hold_rows();
    }
    // Nothing looks different for it.
    tx.live_only();
}

pub(super) fn hairline(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).w_full().fill(p.t.separator).a11y_hidden()
}

//! The window as a whole: the sidebar, the page, and what lies over them.

mod content;
mod layout;
mod ringed;
mod root;

use std::cell::RefCell;

use rune::{Cx, El, el};

use super::FOLD;
use super::focus::fetch;
use super::kit::{self, Ui};
use crate::state::AppState;
use crate::theme::Paint;
use content::{beside_each_other, search_over};
use layout::{Layout, zoomed};
use ringed::ringed;
use root::root;

pub use layout::page_width;

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let desktop = s.desktop;
    cx.reduced_motion(desktop.still);
    let room = Layout::of(s, cx);
    let mut p = Paint::new(desktop.palette, desktop.contrast, cx.env().scale * room.zoom).rounded(desktop.rounding);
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

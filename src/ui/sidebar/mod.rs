//! The sidebar with the pages, as a list or folded to icons.

mod attention;
mod enter;
mod field;
mod pages;
mod rail;
mod result;
mod results;

use rune::tok::space;
use rune::{El, ScrollSpec, Side, col, text};

use super::kit::{self, Pressed, TIP_DELAY, Ui, tipped_with};
use super::{RAIL, icons};
use crate::state::{AppState, Pages};
use crate::theme::{Paint, type_};

pub(super) use attention::trouble_count;
pub use enter::enter;

/// The button that folds the sidebar to icons, and opens it again.
pub(super) fn fold(u: &Ui) -> El {
    const KEY: &str = "fold-sidebar";
    let folded = u.s.views.folded;
    let word = if folded { "Expand the sidebar" } else { "Collapse the sidebar" };
    let button =
        kit::icon_button(u.p, KEY, &icons::SIDEBAR, word, 28.0).expanded(!folded).pressed_tx(|s: &mut AppState, tx| {
            // The names and the icons alone would be seen through each other.
            tx.instant();
            s.fold_sidebar();
            s.note_focus(Some(KEY));
        });
    tipped_with(u, button, KEY, word, atmos_protocol::Shortcut::Sidebar.keys(), (Side::Bottom, TIP_DELAY))
}

pub(super) fn sidebar(u: &Ui, width: f32) -> El {
    let (s, p, folded) = (u.s, u.p, width <= RAIL);
    let listed = !s.searching() || folded;
    note(u, listed, folded);
    let list = col().key("nav").w_full().px(space::S2).pt(space::S2).pb(space::S3);
    let list = if listed { pages::all(u, list, folded) } else { results::all(u, list, width) };
    let search = if folded { rail::search_button(u) } else { field::search_field(u) };
    col().key("sidebar").w(width).h_full().fill(p.sidebar).child(search).child(
        col()
            .key("nav-scroll")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(18.0)
            .scroll_margin(space::S6)
            .on_scroll_offset({
                let scrolled = s.sidebar.scrolled.clone();
                move |at| scrolled.set([at.offset[1], at.max[1]])
            })
            .child(list),
    )
}

/// Notes where the open page is in the list, to keep it in sight.
fn note(u: &Ui, listed: bool, folded: bool) {
    let sidebar = &u.s.sidebar;
    let list = u.cx.layout_with("nav-scroll", |[_, y, _, h]| (y, h));
    sidebar.height.set(list.map(|(_, h)| h));
    let open = u.cx.layout_with(&format!("nav-{}", u.s.active_hub.slug()), |[_, y, _, h]| (y, y + h));
    sidebar.row.set(list.zip(open).map(|((top, _), (from, to))| (from - top, to - top)));
    sidebar.shown.set(listed.then_some(if folded { Pages::Folded } else { Pages::Named }));
}

/// The heading of pages, or of results.
fn group_label(p: Paint, name: &str) -> El {
    text(name).key("group-label").font(type_::CAPTION).color(p.text_tertiary).ml(space::S2).mb(space::S1)
}

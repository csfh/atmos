//! The sidebar with the pages, as a list or folded to icons.

use rune::tok::space;
use rune::{El, ScrollSpec, Side, col, icon, row, text};

use super::kit::{self, Pressed, TIP_DELAY, Ui, tipped_with};
use super::{BAR, RAIL, icons};
use crate::state::{AppState, Pages};
use crate::theme::{Paint, type_};

mod field;
mod hubs;
mod results;

pub(super) use hubs::trouble_count;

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
    tipped_with(u, button, KEY, word, crate::pages::Shortcut::Sidebar.keys(), (Side::Bottom, TIP_DELAY))
}

pub(super) fn sidebar(u: &Ui, width: f32) -> El {
    let (s, p) = (u.s, u.p);
    let (folded, room) = (width <= RAIL, width - results::BESIDE);
    let list = col().key("nav").w_full().px(space::S2).pt(space::S2).pb(space::S3);
    let listed = !s.searching() || folded;
    let list_at = u.cx.layout_with("nav-scroll", |[_, y, _, h]| (y, h));
    s.sidebar.height.set(list_at.map(|(_, h)| h));
    let open = u.cx.layout_with(&format!("nav-{}", s.active_hub.slug()), |[_, y, _, h]| (y, y + h));
    s.sidebar.row.set(list_at.zip(open).map(|((top, _), (from, to))| (from - top, to - top)));
    s.sidebar.shown.set(listed.then_some(if folded { Pages::Folded } else { Pages::Named }));
    let list = if listed { hubs::all(u, list, (folded, room)) } else { results::all(u, list, width, room) };

    let mut bar = col().key("sidebar").w(width).h_full().fill(p.sidebar);
    if folded {
        bar = bar.child(
            row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(
                tipped_with(
                    u,
                    hubs::rail_button(p, "search-open", "Search settings", false),
                    "search-open",
                    "Search settings",
                    "/",
                    (Side::Right, 0.0),
                )
                .pressed(AppState::open_search)
                .child(icon(&icons::SEARCH, 18.0).key("icon").color(p.t.text_secondary).group_color(p.t.text)),
            ),
        );
    } else {
        bar = bar.child(field::search_field(u));
    }
    bar.child(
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

fn group_label(p: Paint, name: &str) -> El {
    text(name).key("group-label").font(type_::CAPTION).color(p.text_tertiary).ml(space::S2).mb(space::S1)
}

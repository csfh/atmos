//! Draws a page from its data in [`crate::pages`].

mod beside;
mod buttons;
mod entry;
mod heads;
mod links;
mod lists;
mod long_list;
mod rooms;
mod sections;
mod settings;
#[cfg(test)]
mod tests;

use std::time::Instant;

use rune::tok::space;
use rune::{El, ScrollSpec, Transition, col, text};

pub use links::{link_row, link_row_by, wellness_row};
pub use lists::with_results;
pub use rooms::lists;
pub use settings::{remark, setting};

use crate::hub::Hub;
use crate::pages;
use crate::state::page_key;
use crate::theme::type_;
use crate::ui::LANDING;
use crate::ui::kit::{Ui, together, with_scroll_bar};
use lists::looked_at;
use sections::section;

/// The most that a page takes of a wide window, and the one with the charts.
pub const PAGE: f32 = 720.0;
pub const WIDE: f32 = 1104.0;

/// Keyed by hub, so each one opens at its top.
pub fn page(u: &Ui) -> El {
    let hub = u.s.active_hub;
    u.s.long.looked_at.replace(looked_at(u));
    let sections = pages::of(hub).iter().enumerate().filter_map(|(i, s)| section(u, i, s));
    let body =
        col().key(format!("hub-{}", hub.slug())).w_full().gap(space::S6).child(header(u, hub)).children(sections);
    let key = page_key(hub);
    let scrolled = col()
        .focus_return(LANDING)
        // One page is there where the last was. Faded, both could be seen through each other.
        .transition(Transition::none())
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(16.0)
        .scroll_margin(60.0)
        // What comes and goes above doesn't move what is read. For what is pressed, see `steady_page`.
        .scroll_anchor()
        .on_scroll_offset({
            let (scrolled, height, stirred) =
                (u.s.scroll.at.clone(), u.s.scroll.height.clone(), u.s.still.stirred.clone());
            move |at| {
                let [had, end] = scrolled.replace([at.offset[1], at.max[1]]);
                // Another page, or one that has grown, isn't scrolled by anybody.
                if (had - at.offset[1]).abs() > 1.0 && end == at.max[1] {
                    stirred.set(Some(Instant::now()));
                }
                height.set(at.viewport[1]);
            }
        })
        .child(
            col()
                .key("page-gutter")
                .w_full()
                .px(space::S6)
                .pt(space::S6)
                .pb(40.0)
                .items_center()
                .child(col().key("page").w_full().max_w(if u.page > PAGE { WIDE } else { PAGE }).child(body)),
        );
    // The bar has the gutter to itself.
    with_scroll_bar(u, &format!("{key}-scroll-area"), &key, "page-gutter", scrolled).grow(1.0)
}

fn header(u: &Ui, hub: Hub) -> El {
    let p = u.p;
    col()
        .key("page-header")
        .gap(space::S1)
        .px(space::S1)
        .child(text(hub.label()).key("title").role("heading").level(1).font(type_::DISPLAY).color(p.t.text))
        .child(text(together(hub.description())).key("subtitle").font(type_::BODY).color(p.t.text_secondary).wrap())
}

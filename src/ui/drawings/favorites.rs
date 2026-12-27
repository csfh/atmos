//! The favorite pages.

use rune::tok::space;
use rune::{El, row};

use crate::hub::Hub;
use crate::pages::{Found, link_key};
use crate::phrases::moved_to;
use crate::state::AppState;
use crate::ui::icons;
use crate::ui::kit::{
    self, Moving, Ui, by_keys, heard, more_button, note_row, nothing, page_offers, rows, rows_between, star,
};
use crate::ui::page::link_row_by;

pub(super) fn favorites(u: &Ui) -> El {
    let own_page = u.s.active_hub == Hub::Favorites;
    let all = u.s.favorites();
    let key_of = |hub: Hub| format!("favorite-{}", hub.slug());
    let keys = all.iter().map(|&hub| key_of(hub)).collect();
    let moving = Moving::of(u, keys, |s: &mut AppState, at, to| s.place_favorite(at, to));
    let link = |(at, hub): (usize, Hub)| {
        let key = key_of(hub);
        // Its icon is the handle: a finger on the rest scrolls the page.
        let handle = |icon: El| {
            let icon = icon.key(format!("handle-{}", hub.slug()));
            if !moving.can() {
                return icon;
            }
            moving.handle(u, at, icon).on_press(move |s: &mut AppState| {
                if !s.hand.dropped {
                    s.lead(&Found::page(hub), &link_key(hub));
                }
            })
        };
        let offers = page_offers(u, hub);
        // A single one has nowhere to go, and its star is there already.
        let more = (own_page && all.len() > 1)
            .then(|| more_button(u, &key, &format!("{key} more"), hub.label(), offers.clone()));
        let link = kit::about(u, &key, offers, link_row_by(u, hub, handle)).min_w(0.0).grow(1.0);
        let row = row().key(key).w_full().center_y().child(link).on_key(by_keys(move |s, by, tx| {
            s.move_favorite(hub, by);
            tx.scroll_into_view(format!("favorite-{}", hub.slug()));
        }));
        let row = moving.place(u.p, at, row);
        if !own_page {
            return row;
        }
        row.pr(space::S2).gap(space::S1).children(more).child(star(
            u,
            hub,
            &format!("star-{}", hub.slug()),
            Some(hub.label()),
        ))
    };
    let mut links: Vec<_> = all.iter().copied().enumerate().map(link).collect();
    if links.is_empty() && own_page {
        let how = "Right-click a page in the sidebar, or press the star at its top, to add it here and on Home.";
        return nothing(u.p, "nothing-yet", &icons::FAVORITES, "No favorites yet", how);
    }
    if links.is_empty() {
        return rows(u.p, vec![note_row(u.p, "no-favorites", "Press the star at the top of a page to add it here.")]);
    }
    if own_page && all.len() > 1 {
        links.insert(0, note_row(u.p, "moving", "Drag a page by its icon to move it."));
    }
    let moved = u.s.hand.moved_favorite.and_then(|hub| {
        let at = all.iter().position(|&other| other == hub)?;
        Some(moved_to(hub.label(), at + 1, all.len()))
    });
    rows_between(u.p, links, &moving.lines).child(heard(moved.unwrap_or_default()))
}

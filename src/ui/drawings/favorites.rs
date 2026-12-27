//! The favorite pages.

use atmos_protocol::Hub;
use rune::tok::space;
use rune::{El, row};

use crate::state::{AppState, moved_to};
use crate::ui::icons;
use crate::ui::kit::{
    self, Moving, Ui, by_keys, heard, more_button, note_row, nothing, page_offers, rows, rows_between, star,
};
use crate::ui::page::page_row;

fn key_of(hub: Hub) -> String {
    format!("favorite-{}", hub.slug())
}

pub(super) fn favorites(u: &Ui) -> El {
    let own_page = u.s.active_hub == Hub::Favorites;
    let all = u.s.favorites();
    if all.is_empty() && own_page {
        let how = "Right-click a page in the sidebar, or press the star at its top, to add it here and on Home.";
        return nothing(u.p, "nothing-yet", &icons::FAVORITES, "No favorites yet", how);
    }
    if all.is_empty() {
        return rows(u.p, vec![note_row(u.p, "no-favorites", "Press the star at the top of a page to add it here.")]);
    }
    let keys = all.iter().map(|&hub| key_of(hub)).collect();
    let moving = Moving::of(u, keys, |s: &mut AppState, at, to| s.place_favorite(at, to));
    let mut links: Vec<_> = all.iter().enumerate().map(|(at, &hub)| link(u, &moving, (at, all.len()), hub)).collect();
    if own_page && all.len() > 1 {
        links.insert(0, note_row(u.p, "moving", "Drag a page by its icon to move it."));
    }
    let moved = u.s.hand.moved_favorite.and_then(|hub| {
        let at = all.iter().position(|&other| other == hub)?;
        Some(moved_to(hub.label(), at + 1, all.len()))
    });
    rows_between(u.p, links, &moving.lines).child(heard(moved.unwrap_or_default()))
}

/// One of them, at its place among so many. On their own page each has its star and a menu.
fn link(u: &Ui, moving: &Moving, (at, count): (usize, usize), hub: Hub) -> El {
    let key = key_of(hub);
    // Its icon is the handle: a finger on the rest scrolls the page.
    let (handle, own) = (format!("handle-{}", hub.slug()), key.clone());
    let handled = |icon: El| {
        let icon = icon.key(handle);
        if !moving.can() {
            return icon;
        }
        moving.handle(u, at, icon).on_press(move |s: &mut AppState| {
            if !s.hand.dropped {
                s.lead(&hub.into(), &own);
            }
        })
    };
    let offers = page_offers(u, hub);
    let link = kit::about(u, &key, offers.clone(), page_row(u, &format!("{key} link"), hub, handled));
    let row = row().key(&*key).w_full().center_y().child(link.min_w(0.0).grow(1.0));
    let row = row.on_key(by_keys(move |s, by, tx| {
        s.move_favorite(hub, by);
        tx.scroll_into_view(key_of(hub));
    }));
    let row = moving.place(u.p, at, row);
    if u.s.active_hub != Hub::Favorites {
        return row;
    }
    // A single one has nowhere to go, and its star is there already.
    let more = (count > 1).then(|| more_button(u, &key, &format!("{key} more"), hub.label(), offers));
    let star = star(u, hub, &format!("star-{}", hub.slug()), Some(hub.label()));
    row.pr(space::S2).gap(space::S1).children(more).child(star)
}

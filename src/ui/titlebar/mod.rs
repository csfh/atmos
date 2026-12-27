//! The bar over the page.

mod buttons;

use rune::tok::space;
use rune::{El, el, row};

use super::kit::{self, Ui, star};
use super::sidebar::fold;
use super::{BAR, crumbs, service};
use buttons::{changes, way};

pub(super) fn titlebar(u: &Ui) -> El {
    let (s, hub) = (u.s, u.s.active_hub);
    // The star shows it, but the focus is elsewhere.
    let said = match (s.page.told_star, s.is_starred(hub)) {
        (false, _) => s.arrival.told.as_str(),
        (true, true) => "Added to Favorites",
        (true, false) => "Removed from Favorites",
    };
    row()
        .key("titlebar")
        .h(BAR)
        .w_full()
        .px(space::S3)
        .center_y()
        .justify_between()
        .window_drag()
        .child(
            row()
                .key("way")
                .center_y()
                .children((!s.sidebar.narrow.get()).then(|| fold(u)))
                .child(way(u, false))
                .child(way(u, true))
                .child(el().key("gap").w(2.0))
                .child(crumbs::breadcrumb(u)),
        )
        // What is always there is last, so that it stays where it is from page to page. Some have no star.
        .child(
            row()
                .key("tools")
                .gap(space::S2)
                .center_y()
                .children(changes(u))
                .children(hub.can_be_favorite().then(|| star(u, hub, "favorite", None)))
                .child(service::status(u))
                .child(kit::heard(said.into())),
        )
}

//! The favorite pages, and their order.

use atmos_protocol::Hub;
use atmos_protocol::view::{Call, Place};
use serde_json::Value as Json;

use super::AppState;
use super::toasts::Toast;
use crate::feed::{Finished, Work};

/// The setting with the favorites, by their names in the order to list them.
const FAVORITES: &str = "atmos.favorites";

impl AppState {
    /// The favorite pages, in their order.
    pub fn starred(&self) -> Vec<Hub> {
        // A later Atmos may have others.
        let known = |slug: &str| Hub::from_slug(slug).filter(|hub| hub.can_be_favorite());
        match self.feed.setting(FAVORITES).and_then(Json::as_str) {
            Some(asked) => asked.split(' ').filter_map(known).collect(),
            None => self.feed.frame().favorites.iter().filter_map(|slug| known(slug)).collect(),
        }
    }

    pub fn is_starred(&self, hub: Hub) -> bool {
        self.starred().contains(&hub)
    }

    fn star(&mut self, all: &[Hub]) {
        let slugs: Vec<_> = all.iter().map(|hub| hub.slug()).collect();
        self.run(&Call::set(FAVORITES, slugs.join(" ")));
    }

    /// The favorites to list. On their own page, one that was just taken off stays until the page is
    /// left, so that it can be put back.
    pub fn favorites(&self) -> Vec<Hub> {
        // One can be added from the sidebar meanwhile.
        let new = self.starred().into_iter().filter(|hub| !self.page.listed.contains(hub));
        self.page.listed.iter().copied().chain(new).collect()
    }

    pub fn toggle_favorite(&mut self, hub: Hub) {
        self.tips.on = None;
        // What it says may not be so any more.
        self.toasts.all.retain(|toast| toast.key != FAVORITES);
        self.starring = None;
        if self.active_hub == Hub::Favorites {
            self.page.listed = self.favorites();
        }
        let mut all = self.starred();
        match all.iter().position(|&of| of == hub) {
            Some(at) => _ = all.remove(at),
            None => all.push(hub),
        }
        // One that is still listed comes back to its place there.
        all.sort_by_key(|of| self.page.listed.iter().position(|had| had == of).unwrap_or(usize::MAX));
        self.star(&all);
    }

    /// Where a favorite is among those that are listed, and the place above (-1) or below (1) it, if there is one.
    pub fn neighbor(&self, hub: Hub, by: isize) -> Option<(usize, usize)> {
        let all = self.favorites();
        let at = all.iter().position(|&of| of == hub)?;
        at.checked_add_signed(by).filter(|to| *to < all.len()).map(|to| (at, to))
    }

    pub fn move_favorite(&mut self, hub: Hub, by: isize) {
        let Some((at, to)) = self.neighbor(hub, by) else { return };
        self.place_favorite(at, to);
    }

    /// Has the favorite listed `at` a place go `to` another. Those between make room.
    pub fn place_favorite(&mut self, at: usize, to: usize) {
        let mut all = self.favorites();
        if at == to || at.max(to) >= all.len() {
            return;
        }
        let hub = all.remove(at);
        all.insert(to, hub);
        self.hand.moved_favorite = Some(hub);
        // One that was taken off is only listed.
        let kept = self.starred();
        self.star(&all.iter().copied().filter(|hub| kept.contains(hub)).collect::<Vec<_>>());
        if !self.page.listed.is_empty() {
            self.page.listed = all;
        }
    }

    /// Ctrl+D, as in browsers. False for a page that can't be a favorite.
    pub fn star_page(&mut self) -> bool {
        let can = self.active_hub.can_be_favorite();
        if can && !self.alone() {
            self.page.told_star = true;
            self.toggle_favorite(self.active_hub);
        }
        can
    }

    /// From a menu. The star of the open page shows it, and those on the page of the favorites. Of any other
    /// page nothing would, so that is told once it is done.
    pub fn star_from_afar(&mut self, hub: Hub) {
        if hub == self.active_hub {
            self.star_page();
            return;
        }
        self.toggle_favorite(hub);
        self.starring = Some(hub).filter(|_| self.active_hub != Hub::Favorites);
    }

    /// Tells of a page that was made a favorite from afar, with a way back. Which page it was is known. That it was
    /// the wrong one may not have been. Says whether this was that.
    pub(super) fn tell_starred(&mut self, over: &Finished) -> bool {
        let (Work::Done(outcome), true) = (&over.work, over.call.key == FAVORITES) else { return false };
        let Some(hub) = self.starring.take() else { return true };
        let text = if self.is_starred(hub) { "Added to Favorites" } else { "Removed from Favorites" };
        self.toast(Toast {
            key: FAVORITES.into(),
            at: Place::from(hub),
            of: hub.label().into(),
            text: text.into(),
            failed: false,
            back: outcome.back.clone(),
            until: None,
        });
        true
    }
}

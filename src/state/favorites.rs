//! The favorite pages, and their order.

use crate::hub::Hub;
use crate::metrics::{AtmosChangesRow, Metric, Turn, Value};
use crate::state::AppState;
use crate::state::toasts::{STARRED, Toast};

/// The pages that list the favorites would only lead to themselves.
pub fn can_be_favorite(hub: Hub) -> bool {
    !matches!(hub, Hub::Home | Hub::Favorites)
}

impl AppState {
    /// The favorite pages, in their order. Until atmosd has said which they are, they are those of the last time.
    pub fn starred(&self) -> Vec<Hub> {
        let slugs: Vec<&str> = match self.metrics.text(Metric::AtmosFavorites) {
            Some(slugs) => slugs.split(' ').collect(),
            None => self.prefs.favorites.iter().map(String::as_str).collect(),
        };
        // A later Atmos may have others.
        slugs.into_iter().filter_map(Hub::from_slug).filter(|&hub| can_be_favorite(hub)).collect()
    }

    pub fn is_starred(&self, hub: Hub) -> bool {
        self.starred().contains(&hub)
    }

    fn star(&mut self, all: &[Hub]) {
        let slugs: Vec<_> = all.iter().map(|hub| hub.slug()).collect();
        self.metrics.set(Metric::AtmosFavorites, Value::Text(slugs.join(" ")));
    }

    /// The favorites to list. On their own page, one that was just taken off stays until the page is
    /// left, so that it can be put back.
    pub fn favorites(&self) -> Vec<Hub> {
        // One can be added from the sidebar meanwhile.
        let new = self.starred().into_iter().filter(|hub| !self.listed.contains(hub));
        self.listed.iter().copied().chain(new).collect()
    }

    pub fn toggle_favorite(&mut self, hub: Hub) {
        self.tip = None;
        // What it says may not be so any more.
        self.toasts.retain(|toast| toast.key != STARRED);
        if self.active_hub == Hub::Favorites {
            self.listed = self.favorites();
        }
        let mut all = self.starred();
        match all.iter().position(|&of| of == hub) {
            Some(at) => _ = all.remove(at),
            None => all.push(hub),
        }
        // One that is still listed comes back to its place there.
        all.sort_by_key(|of| self.listed.iter().position(|had| had == of).unwrap_or(usize::MAX));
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
        self.moved_favorite = Some(hub);
        // One that was taken off is only listed.
        let kept = self.starred();
        self.star(&all.iter().copied().filter(|hub| kept.contains(hub)).collect::<Vec<_>>());
        if !self.listed.is_empty() {
            self.listed = all;
        }
    }

    /// Ctrl+D, as in browsers. Held down, it does this once. Not for a page that can't be a favorite.
    pub fn star_page(&mut self, repeated: bool) -> bool {
        let can = can_be_favorite(self.active_hub);
        if can && !repeated && !self.alone() {
            self.told_star = true;
            self.toggle_favorite(self.active_hub);
        }
        can
    }

    /// From a menu. The star of the open page shows it, and those on the page of the favorites. Of any other
    /// page nothing would.
    pub fn star_from_afar(&mut self, hub: Hub) {
        if hub == self.active_hub {
            self.star_page(false);
            return;
        }
        self.toggle_favorite(hub);
        if self.active_hub == Hub::Favorites {
            return;
        }
        let text = if self.is_starred(hub) { "Added to Favorites" } else { "Removed from Favorites" };
        self.toasts.push(Toast { key: STARRED.into(), hub, text: text.into(), failed: false, until: None });
    }

    /// Undoes what [`AppState::star_from_afar`] did last, which is the last change of the favorites. That may be
    /// undone already.
    pub fn unstar_from_afar(&mut self) {
        self.toasts.retain(|toast| toast.key != STARRED);
        let favorites = Metric::AtmosFavorites.name();
        let mut changes = self.metrics.table::<AtmosChangesRow>().into_iter();
        let last = changes.find(|change| change.name == favorites);
        if let Some(last) = last.filter(|change| change.undo == Some(true)) {
            self.metrics.turn(Turn::Undo, &last);
        }
    }
}

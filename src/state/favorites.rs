//! The favorite pages, and their order.

use crate::hub::Hub;
use crate::prefs::Prefs;
use crate::state::AppState;
use crate::state::toasts::{STARRED, Toast};

impl AppState {
    /// The favorites to list. On their own page, one that was just taken off stays until the page is
    /// left, so that it can be put back.
    pub fn favorites(&self) -> Vec<Hub> {
        // One can be added from the sidebar meanwhile.
        let new = self.prefs.favorites().filter(|hub| !self.listed.contains(hub));
        self.listed.iter().copied().chain(new).collect()
    }

    pub fn toggle_favorite(&mut self, hub: Hub) {
        self.tip = None;
        // What it says may not be so any more.
        self.toasts.retain(|toast| toast.key != STARRED);
        if self.active_hub == Hub::Favorites {
            self.listed = self.favorites();
        }
        if let Err(reason) = self.prefs.toggle_favorite(hub, &self.listed) {
            eprintln!("atmos: the favorites were not saved: {reason}");
        }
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
        if let Err(reason) = self.prefs.order_favorites(&all) {
            eprintln!("atmos: the favorites were not saved: {reason}");
        }
        if !self.listed.is_empty() {
            self.listed = all;
        }
    }

    /// Ctrl+D, as in browsers. Held down, it does this once. Not for a page that can't be a favorite.
    pub fn star_page(&mut self, repeated: bool) -> bool {
        let can = Prefs::can_be_favorite(self.active_hub);
        if can && !repeated {
            self.starred = true;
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
        self.before_star = self.prefs.favorites().collect();
        self.toggle_favorite(hub);
        if self.active_hub == Hub::Favorites {
            return;
        }
        let text = if self.prefs.is_favorite(hub) { "Added to Favorites" } else { "Removed from Favorites" };
        self.toasts.push(Toast { key: STARRED.into(), hub, text: text.into(), failed: false, until: None });
    }

    /// Takes back what [`AppState::star_from_afar`] did last. One that was taken off goes back to its place.
    pub fn unstar_from_afar(&mut self, hub: Hub) {
        self.toasts.retain(|toast| toast.key != STARRED);
        let before = std::mem::take(&mut self.before_star);
        if self.prefs.is_favorite(hub) != before.contains(&hub)
            && let Err(reason) = self.prefs.toggle_favorite(hub, &before)
        {
            eprintln!("atmos: the favorites were not saved: {reason}");
        }
    }
}

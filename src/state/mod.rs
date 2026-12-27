//! What the window remembers, and what pressing something does.

mod appearance;
mod arrival;
mod carried;
mod charts;
mod dialogs;
mod displays;
mod favorites;
mod fields;
mod finishing;
mod focus;
mod goal;
mod keys;
mod levels;
mod lists;
mod menus;
mod moving;
mod pressing;
mod scroll;
mod search;
mod sidebar;
mod still;
mod tips;
mod toasts;
mod views;
mod visits;

use std::cell::Cell;
use std::collections::BTreeSet;

use atmos_protocol::Hub;

pub use appearance::{Look, WALLPAPERS};
pub use arrival::{Arrival, Followed, Landing, Ringed};
pub use carried::*;
pub use charts::Charts;
pub use dialogs::*;
pub use displays::{Arranged, Held};
pub use focus::Focus;
pub use goal::{Goal, NEW};
pub use keys::*;
pub use levels::{Nudged, Picked, slider_key};
pub use lists::{Long, SEARCHED, is_searched};
pub use menus::*;
pub use moving::{MovedRow, moved_to};
pub use pressing::Staged;
pub use scroll::{Across, Scroll};
pub use search::{Search, result_key};
pub use sidebar::*;
pub use still::{Still, row_key, section_key, setting_key};
pub use tips::Tips;
pub use toasts::{Toast, Toasts};
pub use views::Views;
pub use visits::{Trail, Visit};

use crate::desktop::{Desktop, Following};
use crate::feed::Feed;
use crate::memory::Memory;
use crate::theme::Palette;

/// All of it. What is only so while a page is open begins anew with the next one: see [`AppState::open`].
#[derive(Default)]
pub struct AppState {
    pub active_hub: Hub,
    /// What has the window look again after a while.
    pub alarm: crate::alarm::Alarm,
    /// Everything atmosd has said, and what it was asked to do.
    pub feed: Feed,
    /// How the desktop looks, for the window to go with it, and what tells once that is another way.
    pub desktop: Desktop,
    pub following: Following,
    /// How the window looked last, for the next one.
    pub memory: Memory,
    pub views: Views,
    /// As atmosd had them last. What is another way there now was set elsewhere.
    pub views_read: Views,
    pub search: Search,
    pub menu: Menus,
    pub form: Form,
    pub sidebar: Sidebar,
    /// How large the window is, and how large it was in the frame before.
    pub room: Cell<Option<(f32, f32)>>,
    pub room_before: Option<(f32, f32)>,
    pub scroll: Scroll,
    /// The colors that the window was drawn in last.
    pub painted: Option<Palette>,
    /// The page that the title of the window names, for whoever looks for it among others.
    pub titled: Option<Hub>,
    /// When that was, on Rune's clock.
    pub opened_at: f64,
    pub page: Page,
    pub hand: Hand,
    pub arrival: Arrival,
    pub trail: Trail,
    pub overlay: Option<Overlay>,
    pub long: Long,
    pub focus: Focus,
    /// How often the dot at the top has beaten, and when it did last.
    pub beats: u32,
    pub beat_at: f64,
    /// Something under way that says what to do meanwhile.
    pub staged: Option<Staged>,
    pub look: Look,
    pub toasts: Toasts,
    /// The page that was just made a favorite, or no longer, from elsewhere.
    pub starring: Option<Hub>,
    /// What another start of Atmos asked this window for.
    pub goal: Option<Goal>,
    /// The page that Atmos is started anew on, once this window has closed.
    pub anew: Option<Hub>,
    /// Another window is in use.
    pub away: bool,
    pub still: Still,
    pub tips: Tips,
    /// Since when atmosd is gone, on Rune's clock, and whether that is long enough to say so.
    pub gone: Option<(f64, bool)>,
    /// The button that copied something just now, by its key, and until when it says so, on Rune's
    /// clock. The next frame sets that.
    pub copied: Option<(String, Option<f64>)>,
    pub charts: Charts,
}

/// What is known of the open page, and has no other part to be in.
#[derive(Default)]
pub struct Page {
    /// The favorites as their page listed them before one was taken off.
    pub listed: Vec<Hub>,
    /// Whether it was made a favorite, or no longer, from the keyboard.
    pub told_star: bool,
    /// Its lists whose room is remembered, by key.
    pub measured: BTreeSet<String>,
}

impl AppState {
    /// Whether atmosd is gone for longer than a restart takes.
    pub fn alone(&self) -> bool {
        self.feed.lost().is_some() && self.gone.is_some_and(|(_, told)| told)
    }

    /// Whether the menu with this name is open.
    pub fn shows_menu(&self, menu: &str) -> bool {
        matches!(&self.overlay, Some(Overlay::Menu(of)) if of == menu)
    }
}

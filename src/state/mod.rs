//! What the window remembers, and what pressing something does.

mod appearance;
mod carried;
mod changes;
mod dialogs;
mod favorites;
mod fields;
mod levels;
mod lists;
mod scroll;
mod search;
mod sidebar;
mod span;
mod tips;
mod toasts;
mod views;
mod visits;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

pub use appearance::Look;
pub use carried::*;
pub use changes::*;
pub use dialogs::*;
pub use favorites::can_be_favorite;
pub use levels::*;
pub use lists::{Long, Still};
pub use scroll::Scroll;
pub use search::Search;
pub use sidebar::*;
pub use span::*;
pub use tips::Tips;
pub use toasts::*;
pub use views::Views;
pub use visits::*;

use crate::hub::Hub;
use crate::memory::Memory;
use crate::metrics::{Feed, Metric, Offered, Work};
use crate::pages;
use crate::theme::Palette;

/// All of it. What belongs together is in a part of its own.
#[derive(Default)]
pub struct AppState {
    pub active_hub: Hub,
    /// What has the window look again after a while.
    pub alarm: crate::alarm::Alarm,
    /// Pages that are likely to be opened next, which are read until they have been once.
    pub near: Vec<Hub>,
    /// Everything atmosd reports, and what it was asked to change.
    pub metrics: Feed,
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
    /// The colors of the theme as of the last reading.
    pub painted: Option<Palette>,
    /// The page that the title of the window names, for whoever looks for it among others.
    pub titled: Option<Hub>,
    /// When that was, on Rune's clock.
    pub opened_at: f64,
    /// The favorites as their page listed them before one was taken off, while it is open.
    pub listed: Vec<Hub>,
    /// Whether the open page was made a favorite, or no longer, from the keyboard.
    pub told_star: bool,
    pub hand: Hand,
    pub arrival: Arrival,
    /// The lists of the open page whose room is remembered, by key.
    pub measured: BTreeSet<String>,
    pub trail: Trail,
    pub overlay: Option<Overlay>,
    pub long: Long,
    pub focus: Focus,
    /// See [`pages::List::entries`].
    pub made: RefCell<BTreeMap<Metric, pages::Made>>,
    /// How often the dot at the top has beaten, and when it did last.
    pub beats: u32,
    pub beat_at: f64,
    /// Since when the microphone is tested, and whether what was said is played by now.
    pub listening: Option<(f64, bool)>,
    pub look: Look,
    pub toasts: Toasts,
    /// What another start of Atmos asked this window for.
    pub called: Option<Call>,
    /// Opens Atmos anew on a page, in place of this window. It returns only if that fails, with why. A test has none.
    pub reopens: Option<fn(Hub) -> String>,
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
    /// When what says how long ago something was was last written, on Rune's clock.
    pub aged: f64,
}

/// Where the keyboard is.
#[derive(Default)]
pub struct Focus {
    /// Where the focus last was that can be told, and what was built then. It is one step further
    /// now at most, and what has it must stay built.
    pub key: Option<String>,
    /// How changes went, for the controls to say it as the focus comes back to them. A screen reader
    /// reads out what changes about the focused control, and that a change is over is announced
    /// already. So this is brought up to date only once the focus has moved.
    pub known: BTreeMap<String, Work>,
    /// The focus is moving, and when `known` is due for that.
    pub moving: bool,
    pub known_at: Option<f64>,
}

/// The open menu, whichever that is.
#[derive(Default)]
pub struct Menus {
    /// The menu of a text field, while it is open.
    pub editing: Option<crate::ui::kit::EditMenu>,
    /// The menu of a text that can be copied, while it is open.
    pub context: Option<crate::ui::kit::ContextMenu>,
    /// The highlighted option of a menu that is searched, which Enter chooses. In any other it is
    /// where it opened, which mostly is what is chosen, until the highlight has moved.
    pub pointed: Option<String>,
    /// What was typed to open a menu, and when the last letter was, if more may follow.
    pub word: Option<(String, Option<Instant>)>,
}

impl AppState {
    /// Whether atmosd is gone for longer than a restart takes.
    pub fn alone(&self) -> bool {
        self.metrics.lost().is_some() && self.gone.is_some_and(|(_, told)| told)
    }

    /// Takes in how the last window looked.
    pub fn recall(&mut self, memory: Memory) {
        self.memory.recall(memory);
        let missing = self.memory.missing.iter();
        self.metrics.expect(missing.filter_map(|(name, why)| Some((Metric::from_name(name)?, why.clone()))));
    }

    /// Whether the menu with this name is open.
    pub fn shows_menu(&self, menu: &str) -> bool {
        matches!(&self.overlay, Some(Overlay::Menu(of)) if of == menu)
    }

    /// Remembers where the focus is, or where it is just leaving.
    pub fn note_focus(&mut self, key: Option<&str>) {
        self.focus.key = key.map(Into::into);
        self.long.built = self.long.in_view.clone();
    }

    /// The metrics to follow: those of the open page, and what a search goes through from the moment
    /// that somebody is about to type one.
    pub fn followed_metrics(&self) -> Vec<Metric> {
        let mut all = pages::metrics(self.active_hub);
        all.extend(self.near.iter().flat_map(|&hub| pages::metrics(hub)));
        if self.search.field.focused || self.searching() {
            all.extend(pages::THINGS);
        }
        // Which keys are taken is told as they are typed.
        if matches!(&self.overlay, Some(Overlay::Dialog(dialog)) if dialog.is_for_a_shortcut()) {
            all.push(Metric::KeysShortcuts);
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    /// What a choice offers, with a readable name for each.
    pub fn options(&self, metric: Metric) -> Vec<Offered> {
        match metric.options() {
            Some(fixed) => fixed.iter().map(|value| Offered::new(*value, pages::option_label(metric, value))).collect(),
            None => self.metrics.get(metric).options.clone(),
        }
    }
}

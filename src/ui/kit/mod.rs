//! Controls and surfaces, which know nothing of the pages.

mod buttons;
mod editing;
mod fields;
mod marks;
mod menus;
mod meters;
mod moving;
mod pressing;
mod rest;
mod rows;
mod segments;
mod shortcuts;
mod skeletons;
mod sliders;
mod sparkline;
mod star;
mod surfaces;
mod switches;
mod tiles;
mod tips;
mod words;

pub use buttons::*;
pub use editing::*;
pub use fields::*;
pub use marks::*;
pub use menus::*;
pub use meters::*;
pub use moving::*;
pub use pressing::*;
pub use rest::*;
pub use rows::*;
pub use segments::*;
pub use shortcuts::*;
pub use skeletons::*;
pub use sliders::*;
pub use sparkline::*;
pub use star::*;
pub use surfaces::*;
pub use switches::*;
pub use tiles::*;
pub use tips::*;
pub use words::*;

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};

use rune::tok::space;
use rune::{Cx, El, el};

use crate::state::AppState;
use crate::theme::{Paint, type_};

pub const ROW_PAD: f32 = 12.0;

/// How many rows Page Up and Page Down pass.
pub const PAGE_ROWS: isize = 9;

/// The height of buttons, pickers and text fields, so they line up side by side.
pub const CONTROL: f32 = 28.0;

/// How wide the ring is around what has the keyboard.
pub const RING: f32 = 3.0;

/// How far the ring is from what has a color of its own. Right around it, it would only make that look larger.
pub const CLEAR: f32 = 2.0;

/// The size of a switch, and how long a slider is.
pub const SWITCH: (f32, f32) = (36.0, 21.0);

const SLIDER: f32 = 176.0;

/// A key in short, for `Paint::ringed`.
pub fn named(key: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

pub trait Ringed {
    /// The ring around the control `key` while the keyboard is on it. Rune shows it after Tab and the
    /// arrows; `Paint::ringed` is for where the keyboard got in another way.
    fn ringed(self, p: Paint, key: &str) -> El
    where
        Self: Sized,
    {
        self.ringed_at(0.0, p, key)
    }

    /// The same, this far outside of it.
    fn ringed_at(self, offset: f32, p: Paint, key: &str) -> El;
}

impl Ringed for El {
    fn ringed_at(self, offset: f32, p: Paint, key: &str) -> El {
        let ringed = self.focus_ring(RING, offset, p.ring);
        if p.ringed == Some(named(key)) { ringed.outline(RING, offset, p.ring) } else { ringed }
    }
}

/// What the name of a row and the line under it have beside something this wide, on a page this wide.
fn name_beside(page: f32, taken: f32) -> f32 {
    (page - 2.0 * (space::S1 + ROW_PAD) - space::S6 - taken).floor()
}

fn slider_width(page: f32) -> f32 {
    // Beside the longest that a slider says.
    let left = name_beside(page, SECONDS + space::S3) - NAME;
    if page < NARROW { left.clamp(80.0, 108.0) } else { SLIDER }
}

/// As wide as a slider with its value.
pub fn control_width(page: f32) -> f32 {
    slider_width(page) + space::S3 + skeletons::SAID
}

/// A page narrower than this has fewer columns, and narrower controls.
const NARROW: f32 = 520.0;

/// What drawing a page needs.
pub struct Ui<'a> {
    pub s: &'a AppState,
    pub p: Paint,
    pub cx: &'a Cx<AppState>,
    /// How much larger than usual everything is drawn.
    pub zoom: f32,
    /// How wide the page is.
    pub page: f32,
    /// What lies over the window, such as an open menu. The view mounts it last.
    pub layer: RefCell<Vec<El>>,
    /// What lies over that: the menu of a text field, which may be in a dialog.
    pub top: RefCell<Option<El>>,
    /// How far the lines above the last rows of a card are from their own places while one of those is dragged.
    pub lines: RefCell<Vec<f32>>,
}

impl Ui<'_> {
    /// How long a slider is. On a narrow page it leaves the name beside it enough room.
    pub fn slider_width(&self) -> f32 {
        slider_width(self.page)
    }

    /// How wide a picker is, and choices side by side: as a slider with its value, so that the controls
    /// below each other line up. As wide as what is chosen, a picker would change its size with that.
    pub fn control_width(&self) -> f32 {
        control_width(self.page)
    }

    /// How wide the bar of a level is, if there is room for one beside what it says in full: how much
    /// of a disk is free. What is after it takes this much.
    pub fn level_width(&self, taken: f32) -> Option<f32> {
        const STUB: f32 = 48.0;
        let said = rune::text::advance("412.3 GB of 930.5 GB free", type_::VALUE);
        Some(self.left_beside(said + space::S2 + taken).min(120.0)).filter(|&width| width >= STUB)
    }

    /// What a row has left beside its name and something this wide.
    pub fn left_beside(&self, taken: f32) -> f32 {
        self.name_beside(taken) - NAME
    }

    /// What the name of a row and the line under it have beside something this wide.
    pub fn name_beside(&self, taken: f32) -> f32 {
        name_beside(self.page, taken)
    }

    /// Fewer columns on a narrow page.
    pub fn columns(&self, wide: usize, narrow: usize) -> usize {
        if self.narrow() { narrow } else { wide }
    }

    pub fn narrow(&self) -> bool {
        self.page < NARROW
    }

    /// A control that is of no use without atmosd: it is faint and dead while that is gone. Why is told once,
    /// over the page. `key` is as in [`Ui::served`].
    pub fn needs_service(&self, key: &str, control: El) -> El {
        self.served(key, self.fades(control))
    }

    /// [`Ui::needs_service`], for what only shows the state of the row that is pressed.
    pub fn fades(&self, shown: El) -> El {
        if self.s.alone() { faint(shown.inert()) } else { shown }
    }

    /// What can't be pressed without atmosd. It keeps the keyboard focus for when atmosd is back: meanwhile
    /// something that nobody sees has that. Rune hands it on when an element goes, so there is a mark in `e`
    /// for as long as it can be used. `key` is of `e`, or of what has nothing else in it to press.
    pub fn served(&self, key: &str, e: El) -> El {
        let place = format!("{key} waits");
        if !self.s.alone() {
            return e.child(el().key("handover").absolute(0.0, 0.0).a11y_hidden().focus_return(place));
        }
        let place = el().key(place).absolute(0.0, 0.0).size(1.0, 1.0).focus_return(key);
        // Tab goes by all of them.
        let place = place.focusable(true).tab_index(-1).no_focus_ring();
        self.layer.borrow_mut().push(place.role("group").label("Waiting for the Atmos service"));
        e.inert()
    }

    /// Whether something is on its way that is still being read. Without atmosd nothing is, and nothing may look as if
    /// it were.
    pub fn awaits(&self, reading: bool) -> bool {
        reading && !self.s.alone()
    }
}

/// How a control looks that can't be used. It fades as a whole: with each of its parts faded, what is behind a
/// knob would be seen through it.
pub fn faint(control: El) -> El {
    control.opacity(0.5)
}

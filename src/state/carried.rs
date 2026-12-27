//! A row that is dragged to another place, and what else a hand is on.

use atmos_protocol::Hub;
use atmos_protocol::view::Slide;

use super::displays::{Arranged, Held};
use super::levels::{Nudged, Picked};
use super::moving::MovedRow;

/// A row that is dragged to another place among others. All is in points of the page.
#[derive(Clone, PartialEq, Debug)]
pub struct Carried {
    pub key: String,
    /// How far down the pointer went.
    pub dy: f32,
    /// How far the page was scrolled when it was taken, and is now.
    pub scrolled: [f32; 2],
    /// Where its own place is on the page.
    pub top: f32,
    pub height: f32,
    /// How far it can go up and down among the others.
    pub reach: [f32; 2],
    /// How much of the page can be seen.
    pub room: f32,
    /// When the page last scrolled by itself for it.
    pub at: Option<f64>,
}

impl Carried {
    /// How far from its place it is held. What the page scrolled under the pointer counts, too.
    pub fn by(&self) -> f32 {
        self.dy + self.scrolled[1] - self.scrolled[0]
    }

    /// How fast the page scrolls to show where it is taken, in points a second: the faster, the further it is held
    /// over the edge. Not against the way that the pointer went, as one that was taken at the edge would do.
    pub fn scrolls(&self) -> f32 {
        const EDGE: f32 = 24.0;
        const FASTER: f32 = 12.0;
        const MOST: f32 = 900.0;
        let top = self.top + self.by().clamp(self.reach[0], self.reach[1]) - self.scrolled[1];
        let (above, below) = (EDGE - top, top + self.height + EDGE - self.room);
        if self.dy < 0.0 && above > 0.0 {
            -(above * FASTER).min(MOST)
        } else if self.dy > 0.0 && below > 0.0 {
            (below * FASTER).min(MOST)
        } else {
            0.0
        }
    }
}

/// What the pointer or the keyboard is moving, or has just moved.
#[derive(Default)]
pub struct Hand {
    /// The favorite that was moved last, while the page is open.
    pub moved_favorite: Option<Hub>,
    /// The row of a list that was moved last, while the page is open.
    pub moved_row: Option<MovedRow>,
    /// The row that is dragged.
    pub carried: Option<Carried>,
    /// It was let go in this frame, which is no press.
    pub dropped: bool,
    /// The slider being dragged and where it is. It is set on release.
    pub drag: Option<(Slide, f64)>,
    /// The display that is dragged, or on its way to where it was dropped.
    pub held: Option<Held>,
    pub arranged: Option<Arranged>,
    /// The slider that the keyboard moves.
    pub nudged: Option<Nudged>,
    /// The setting whose choices the keyboard goes through.
    pub picked: Option<Picked>,
}

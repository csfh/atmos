//! How metrics went over time.

mod ago;
mod card;
mod keys;
mod legend;
mod lines;
mod marks;
mod pointed;
mod straightened;
mod told;

use rune::El;

pub use card::chart;
pub use legend::legends;

use crate::ui::kit::{Ui, grid};

/// How high a plot is, and how wide it is before it is stretched to its place.
const HEIGHT: f32 = 72.0;
const WIDTH: f32 = 720.0;

/// A page of this width has two charts beside each other.
pub const PAIRED: f32 = 980.0;

/// How many charts are beside each other.
fn beside_each_other(u: &Ui) -> usize {
    if u.page >= PAIRED { 2 } else { 1 }
}

/// Charts below each other, or in pairs. Tab stops at one of them, Up and Down go through the others in the
/// order they are read, and Left and Right are for the readings of the one with the focus.
pub fn together(u: &Ui, charts: Vec<El>) -> El {
    grid("charts", beside_each_other(u), charts).role("list").label("Charts").focus_group()
}

/// How far below the top of a plot a value is drawn.
fn height_of(value: f64, top: f64) -> f32 {
    (1.0 - (value / top).clamp(0.0, 1.0) as f32) * (HEIGHT - 2.0) + 1.0
}

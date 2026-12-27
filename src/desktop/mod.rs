//! How the desktop looks, for the window to look like it. Only the window needs that, to be a good one, so it reads it by
//! itself. What Atmos shows or sets of the same things is a setting. That goes through atmosd, and never comes from here.

mod colors;
mod corners;
mod following;
mod looking;
mod preferences;
mod text_size;
mod watched;

pub use following::Following;

use crate::theme::{Palette, radius};

/// What Omarchy uses unless told otherwise.
const USUAL_TEXT: f64 = 12.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Desktop {
    /// The colors of the theme.
    pub palette: Palette,
    pub text_size: f64,
    /// How round the corners of windows are.
    pub rounding: f32,
    /// Whether nothing is to move.
    pub still: bool,
    /// Whether edges and texts are to stand out more.
    pub contrast: bool,
}

/// Before anything of it was read.
impl Default for Desktop {
    fn default() -> Desktop {
        Desktop {
            palette: Palette::default(),
            text_size: USUAL_TEXT,
            rounding: radius::WINDOWS,
            still: false,
            contrast: false,
        }
    }
}

impl Desktop {
    /// How much larger than usual to draw everything, to go with its text.
    pub fn zoom(&self) -> f32 {
        (self.text_size.clamp(9.0, 20.0) / USUAL_TEXT) as f32
    }
}

//! The colors that a theme of the desktop has.

use std::hash::{Hash, Hasher};

use atmos_protocol::view::Colors;
use rune::color::hex;

use super::color::{Lch, lch};

/// What a theme says about its look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    pub(super) background: Lch,
    pub(super) foreground: Lch,
    pub(super) accent: Lch,
}

impl Hash for Palette {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for (l, c, h) in [self.background, self.foreground, self.accent] {
            [l, c, h].map(f32::to_bits).hash(state);
        }
    }
}

/// Before any theme has been read.
impl Default for Palette {
    fn default() -> Palette {
        Palette { background: (0.226, 0.021, 280.0), foreground: (0.846, 0.061, 275.0), accent: (0.720, 0.132, 264.0) }
    }
}

impl Palette {
    /// The one of a theme that atmosd tells of.
    pub fn of(theme: &Colors) -> Palette {
        let colors = [("background", &theme.background), ("foreground", &theme.foreground), ("accent", &theme.accent)];
        Palette::from(colors.iter().map(|(name, value)| (*name, value.as_str())))
    }

    /// From the names and values of a `colors.toml`. What it leaves out stays as in the default,
    /// unless that would clash: background and foreground come together or not at all.
    pub fn from<'a>(colors: impl Iterator<Item = (&'a str, &'a str)>) -> Palette {
        let (mut background, mut foreground, mut accent) = (None, None, None);
        for (name, value) in colors {
            match name {
                "background" => background = hex(value).map(lch),
                "foreground" => foreground = hex(value).map(lch),
                "accent" => accent = hex(value).map(lch),
                _ => {}
            }
        }
        let base = Palette::default();
        let (Some(background), Some(foreground)) = (background, foreground) else {
            return base;
        };
        Palette { background, foreground, accent: accent.unwrap_or(foreground) }
    }

    pub fn dark(&self) -> bool {
        self.background.0 < self.foreground.0
    }
}

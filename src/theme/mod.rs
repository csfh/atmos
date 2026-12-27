//! Colour, type and shape tokens.
//!
//! The window wears the active Omarchy theme: neutrals are OKLCH ladders seeded from the background
//! and foreground in its `colors.toml`, and controls take its accent. Overlays are authored for sRGB
//! blending, which is how Rune windows blend by default. (`rune::tok::theme` is authored for linear
//! light, where they come out too faint.)

mod color;
mod paint;
mod palette;
#[cfg(test)]
mod tests;
mod tones;

use rune::tok::{Family, TextStyle};

pub use color::{contrast, laid};
pub use paint::{LINES, Paint};
pub use palette::Palette;

/// The fonts for words and for code, most wanted first. A symbol in any text, such as ☕, has Rune
/// load a font for formulas, and ask it before the ones for Arabic. It has some Arabic letters, but
/// not joined up, so the ones for Arabic are named here, which puts them first.
///
/// Code is in the font that values have: Rune's own choice for it isn't monospaced.
pub const FAMILIES: (&str, &str) =
    ("Inter, Noto Sans Arabic, Noto Naskh Arabic", "ui-monospace, Inter, Noto Sans Arabic, Noto Naskh Arabic");

pub mod type_ {
    use super::{Family, TextStyle};
    pub use rune::tok::type_::{BODY, LABEL};

    pub const DISPLAY: TextStyle = TextStyle::new(22.0, 600.0).lh(28.0).tracking(-0.2);
    pub const HEADING: TextStyle = TextStyle::new(15.0, 600.0).lh(20.0);
    pub const STRONG: TextStyle = TextStyle::new(13.0, 550.0);
    pub const SECTION: TextStyle = TextStyle::new(12.0, 600.0);
    pub const HINT: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
    pub const CAPTION: TextStyle = TextStyle::new(11.0, 500.0);
    /// Digits of one width, so that an amount doesn't jump about as it changes.
    const EVEN: &str = "'tnum' 1";
    /// What the machine reports: amounts, states and names.
    pub const VALUE: TextStyle = HINT.features(EVEN);
    pub const METRIC: TextStyle = DISPLAY.features(EVEN);
    /// What is read letter by letter, in the system's own monospace face: addresses, paths, versions.
    pub const CODE: TextStyle = TextStyle::new(12.0, 400.0).family(Family::SystemMono).lh(16.0);
}

/// The corners where windows have [`WINDOWS`](radius::WINDOWS). See [`Paint::corner`].
pub mod radius {
    /// The rounding of windows that these go with.
    pub const WINDOWS: f32 = CONTROL;
    pub const CONTROL: f32 = 7.0;
    pub const CARD: f32 = 10.0;
}

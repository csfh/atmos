//! How the window looks, to go with the desktop.

use super::AppState;
use crate::metrics::{AppearanceColorsRow, Metric};
use crate::theme::Palette;

/// What is on the page of the themes and the wallpapers.
#[derive(Default)]
pub struct Look {
    /// The theme whose card is first, once another was picked. The cards stay where they are
    /// until the page is left.
    pub first_theme: Option<String>,
    /// Whether only the dark themes show, or only the light ones. Without it all do.
    pub dark_themes: Option<bool>,
    /// The wallpapers that were in use while the page is open, the latest to come first. They stay
    /// in sight, to go back to.
    pub used_wallpapers: Vec<String>,
}

impl AppState {
    /// How much larger than usual to draw everything, to go with the text size of the desktop.
    pub fn zoom(&self) -> f32 {
        /// What Omarchy uses unless told otherwise.
        const USUAL: f64 = 12.0;
        let size = self.metrics.number(Metric::AppearanceTextSize).or(self.memory.text_size).unwrap_or(USUAL);
        (size.clamp(9.0, 20.0) / USUAL) as f32
    }

    /// How round the desktop's windows are, or were the last time.
    pub fn rounding(&self) -> f32 {
        let now = self.metrics.number(Metric::WindowsRounding).or(self.memory.rounding);
        now.map_or(crate::theme::radius::WINDOWS, |px| px as f32)
    }

    /// The theme's colors: the ones atmosd reads, or until then the ones of last time.
    pub fn palette(&self) -> Palette {
        let rows = self.metrics.table::<AppearanceColorsRow>();
        if rows.is_empty() {
            return Palette::from(self.memory.colors.iter().map(|(name, value)| (name.as_str(), value.as_str())));
        }
        Palette::from(rows.iter().map(|row| (row.name.as_str(), row.value.as_str())))
    }
}

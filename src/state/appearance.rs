//! How the window looks, to go with the desktop.

use atmos_metrics::view::Call;

use super::AppState;
use crate::feed::Drawn;
use crate::theme::Palette;

/// How many wallpapers show at first, whether there are three beside each other or two.
pub const WALLPAPERS: usize = 6;

/// What is on the page of the themes and the wallpapers.
#[derive(Default)]
pub struct Look {
    /// The key of the theme whose card is first, once another was picked. The cards stay where they are until the page
    /// is left.
    pub first_theme: Option<String>,
    /// Whether only the dark themes show, or only the light ones. Without it all do.
    pub dark_themes: Option<bool>,
    /// The keys of the wallpapers that were in use while the page is open, the latest to come first. They stay
    /// in sight, to go back to.
    pub used_wallpapers: Vec<String>,
}

impl AppState {
    /// How much larger than usual to draw everything, to go with the text size of the desktop.
    pub fn zoom(&self) -> f32 {
        /// What Omarchy uses unless told otherwise.
        const USUAL: f64 = 12.0;
        let size = self.feed.frame().look.text_size.or(self.memory.text_size).unwrap_or(USUAL);
        (size.clamp(9.0, 20.0) / USUAL) as f32
    }

    /// How round the desktop's windows are, or were the last time.
    pub fn rounding(&self) -> f32 {
        let now = self.feed.frame().look.rounding.or(self.memory.rounding);
        now.map_or(crate::theme::radius::WINDOWS, |px| px as f32)
    }

    /// The theme's colors: the ones atmosd reads, or until then the ones of last time.
    pub fn palette(&self) -> Palette {
        let colors = &self.feed.frame().look.colors;
        if colors.is_empty() {
            return Palette::from(self.memory.colors.iter().map(|(name, value)| (name.as_str(), value.as_str())));
        }
        Palette::from(colors.iter().map(|(name, value)| (name.as_str(), value.as_str())))
    }

    fn drawn(&self) -> impl Iterator<Item = &Drawn> {
        self.feed.page().into_iter().flat_map(|page| page.items()).map(|item| &item.drawn)
    }

    /// Keeps the cards of the themes where they are if this change picks another one.
    pub(super) fn hold_themes(&mut self, call: &Call) {
        let lead = self.drawn().find_map(|drawn| match drawn {
            Drawn::Themes(all) if all.setting == call.key => all.choices.iter().find(|theme| theme.on),
            _ => None,
        });
        if let Some(lead) = lead.map(|theme| theme.key.clone()) {
            self.look.first_theme.get_or_insert(lead);
        }
    }

    /// Remembers the wallpaper in use while its page is open.
    pub fn note_wallpaper(&mut self) {
        let used = self.drawn().find_map(|drawn| match drawn {
            Drawn::Wallpapers(all) => all.choices.iter().find(|choice| choice.on),
            _ => None,
        });
        let Some(now) = used.map(|choice| choice.key.clone()) else { return };
        if !self.look.used_wallpapers.contains(&now) {
            self.look.used_wallpapers.insert(0, now);
            self.look.used_wallpapers.truncate(WALLPAPERS);
        }
    }
}

//! The few colors of a theme that all its others are found from: its surfaces, its ink and its accent.

use rune::tok::Theme;
use rune::{Color, oklch};

use super::color::{Lch, PART, TEXT, contrast, laid, outline, readable};
use super::palette::Palette;

/// What all other colors of a theme are found from.
pub(super) struct Tones {
    pub(super) dark: bool,
    pub(super) high: bool,
    pub(super) page: Lch,
    pub(super) text: Lch,
    pub(super) accent: Lch,
    /// The color of text, of which a little is laid over what stands out a little.
    pub(super) ink: Color,
    pub(super) bg: Color,
    pub(super) sidebar: Color,
    pub(super) card: Color,
    pub(super) raised: Color,
    pub(super) control_track: Color,
    pub(super) selected: Color,
    /// The hardest surface to read on: the lightest in dark mode, the darkest in light mode.
    pub(super) worst: Color,
}

impl Tones {
    pub(super) fn of(palette: Palette, high: bool) -> Tones {
        let Palette { background: (l, c, h), foreground, accent } = palette;
        let dark = palette.dark();
        // Room for the sidebar below black, and for the page above white.
        let l = if dark { l.max(0.03) } else { l };
        let ink = oklch(foreground.0, foreground.1, foreground.2);
        // Not stronger in high contrast: what is chosen would sink into it.
        let control_track = ink.alpha(if dark { 0.075 } else { 0.08 });
        let (sidebar, card, raised) = if dark {
            let card = oklch(l + 0.028, c, h);
            // On a nearly black page a fixed step is too small to see on a track.
            let raised = readable(&[(laid(control_track, card), 1.2)], (l + 0.125, c, h), dark);
            (oklch(l - 0.022, c, h), card, raised)
        } else {
            let card = oklch((l + 0.045).min(0.995), c * 0.35, h);
            (oklch(l - 0.020, c, h), card, card)
        };
        Tones {
            dark,
            high,
            page: (l, c, h),
            text: foreground,
            accent,
            ink,
            bg: oklch(l, c, h),
            sidebar,
            card,
            raised,
            control_track,
            // A little stronger in high contrast. As strong as other washes it would drown what is on it.
            selected: ink.alpha(if dark { 0.10 } else { 0.09 } + if high { 0.04 } else { 0.0 }),
            worst: if dark { card } else { sidebar },
        }
    }

    /// The one for a dark or for a light theme.
    pub(super) fn by(&self, dark: f32, light: f32) -> f32 {
        if self.dark { dark } else { light }
    }

    /// How much the text, the quiet one and the quietest contrast.
    pub(super) fn contrasts(&self) -> [f32; 3] {
        if self.high { [13.0, 9.0, 7.0] } else { [10.0, 6.0, 4.6] }
    }

    pub(super) fn readable(&self, on: &[(Color, f32)], tone: Lch) -> Color {
        readable(on, tone, self.dark)
    }

    /// Text that is quieter than the usual, with this much of its color.
    pub(super) fn quiet(&self, on: &[(Color, f32)], color: f32) -> Color {
        self.readable(on, (self.by(self.page.0 + 0.3, self.page.0 - 0.2), self.text.1 * color, self.text.2))
    }

    /// A menu has fields and hints, which would sink into it if it were as high as a button.
    pub(super) fn menu(&self, hint: Color) -> Color {
        if !self.dark {
            return self.card;
        }
        let (l, c, h) = self.page;
        let read = |menu: Color| contrast(hint, laid(self.control_track, menu)) >= TEXT;
        let lower = |i: i16| oklch(l + 0.125 - f32::from(i) * 0.005, c, h);
        if read(self.raised) { self.raised } else { (0..20).map(lower).find(|&menu| read(menu)).unwrap_or(self.card) }
    }

    /// What Rune itself draws with.
    pub(super) fn theme(&self) -> Theme {
        let Tones { high, ink, bg, sidebar, card, raised, control_track, worst, .. } = *self;
        let [primary, secondary, _] = self.contrasts();
        let boost = if high { 2.2 } else { 1.0 };
        let wash = |a: f32| ink.alpha((a * boost).min(1.0));
        let black = |dark: f32, light: f32| Color::BLACK.alpha(self.by(dark, light));
        Theme {
            bg,
            card,
            // In high contrast every control and card has an edge that can be seen by itself.
            card_border: if high {
                outline(ink, &[sidebar, bg, card, raised], 3.0)
            } else {
                ink.alpha(self.by(0.075, 0.11))
            },
            text: self.readable(&[(worst, primary)], (self.text.0, self.text.1 * 0.5, self.text.2)),
            text_secondary: self.quiet(&[(worst, secondary)], 0.5),
            separator: wash(self.by(0.065, 0.09)),
            control_track,
            control_off: outline(ink, &[card], if high { 3.2 } else { PART }),
            indicator: raised,
            knob: oklch(0.985, 0.0, 0.0),
            hover: wash(0.05),
            press: wash(0.09),
            shadow: black(0.22, 0.07),
            shadow_soft: black(0.12, 0.04),
            edge: black(0.25, 0.12),
            knob_shadow: Color::BLACK.alpha(0.25),
        }
    }
}

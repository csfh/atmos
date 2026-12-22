//! Colour, type and shape tokens.
//!
//! Neutrals are OKLCH ladders seeded from the background and foreground of each Omarchy theme's
//! `colors.toml`. Overlays are authored for sRGB blending, which is how Rune windows blend by
//! default. (`rune::tok::theme` is authored for linear light, where they come out too faint.)

use rune::tok::{Family, TextStyle, Theme};
use rune::{Color, oklch};

use crate::state::Settings;

pub mod type_ {
    use super::{Family, TextStyle};
    pub use rune::tok::type_::{BODY, LABEL};

    pub const DISPLAY: TextStyle = TextStyle::new(22.0, 600.0).lh(28.0).tracking(-0.2);
    pub const HEADING: TextStyle = TextStyle::new(15.0, 600.0).lh(20.0);
    pub const STRONG: TextStyle = TextStyle::new(13.0, 550.0);
    pub const SECTION: TextStyle = TextStyle::new(12.0, 600.0);
    pub const HINT: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
    pub const CAPTION: TextStyle = TextStyle::new(11.0, 500.0);
    /// Values the machine reports, in the system's own monospace face.
    pub const VALUE: TextStyle = TextStyle::new(12.0, 400.0).family(Family::SystemMono);
    pub const METRIC: TextStyle = TextStyle::new(22.0, 600.0).family(Family::SystemMono).lh(28.0);
}

pub mod radius {
    pub const CONTROL: f32 = 7.0;
    pub const CARD: f32 = 10.0;
}

/// Lightness, chroma and hue.
type Lch = (f32, f32, f32);

#[derive(Clone, Copy)]
struct Tones {
    bg: Lch,
    fg: Lch,
}

/// One Omarchy theme, in both appearances.
pub struct Scheme {
    pub slug: &'static str,
    pub name: &'static str,
    dark: Tones,
    light: Tones,
    /// Accent chroma relative to the base table, so Nord stays muted and Tokyo Night vivid.
    vivid: f32,
}

const fn tones(bg: Lch, fg: Lch) -> Tones {
    Tones { bg, fg }
}

pub const SCHEMES: [Scheme; 6] = [
    Scheme {
        slug: "tokyo-night",
        name: "Tokyo Night",
        dark: tones((0.226, 0.021, 280.0), (0.846, 0.061, 275.0)),
        light: tones((0.940, 0.007, 277.0), (0.360, 0.060, 270.0)),
        vivid: 1.0,
    },
    Scheme {
        slug: "catppuccin",
        name: "Catppuccin",
        dark: tones((0.243, 0.030, 284.0), (0.879, 0.043, 272.0)),
        light: tones((0.958, 0.006, 265.0), (0.435, 0.043, 279.0)),
        vivid: 0.9,
    },
    Scheme {
        slug: "gruvbox",
        name: "Gruvbox",
        dark: tones((0.277, 0.004, 80.0), (0.811, 0.057, 81.0)),
        light: tones((0.956, 0.030, 96.0), (0.344, 0.010, 60.0)),
        vivid: 0.75,
    },
    Scheme {
        slug: "nord",
        name: "Nord",
        dark: tones((0.324, 0.023, 264.0), (0.899, 0.016, 263.0)),
        light: tones((0.951, 0.007, 261.0), (0.324, 0.023, 264.0)),
        vivid: 0.6,
    },
    Scheme {
        slug: "kanagawa",
        name: "Kanagawa",
        dark: tones((0.243, 0.017, 285.0), (0.876, 0.039, 99.0)),
        light: tones((0.945, 0.030, 100.0), (0.400, 0.026, 285.0)),
        vivid: 0.75,
    },
    Scheme {
        slug: "rose-pine",
        name: "Rosé Pine",
        dark: tones((0.213, 0.025, 291.0), (0.909, 0.030, 290.0)),
        light: tones((0.970, 0.011, 72.0), (0.460, 0.063, 290.0)),
        vivid: 0.7,
    },
];

pub fn scheme(slug: &str) -> &'static Scheme {
    SCHEMES.iter().find(|s| s.slug == slug).unwrap_or(&SCHEMES[0])
}

/// `accentColor` values, in the order of [`crate::AppState::accent_index`].
pub const ACCENTS: [(&str, &str); 7] = [
    ("blue", "Blue"),
    ("purple", "Purple"),
    ("pink", "Pink"),
    ("red", "Red"),
    ("orange", "Orange"),
    ("yellow", "Yellow"),
    ("green", "Green"),
];

/// Dark and light tones for each of [`ACCENTS`].
const ACCENT_TONES: [(Lch, Lch); 7] = [
    ((0.720, 0.132, 264.0), (0.560, 0.190, 262.0)),
    ((0.720, 0.130, 300.0), (0.550, 0.180, 300.0)),
    ((0.750, 0.140, 350.0), (0.580, 0.190, 352.0)),
    ((0.710, 0.155, 18.0), (0.570, 0.200, 24.0)),
    ((0.770, 0.130, 55.0), (0.620, 0.150, 50.0)),
    ((0.820, 0.120, 85.0), (0.650, 0.130, 80.0)),
    ((0.780, 0.135, 140.0), (0.540, 0.135, 148.0)),
];

/// Everything a component needs to paint itself.
#[derive(Clone, Copy)]
pub struct Paint {
    pub t: Theme,
    pub sidebar: Color,
    /// Buttons, the segmented thumb and anything else sitting on a card.
    pub raised: Color,
    pub text_tertiary: Color,
    /// The active sidebar row.
    pub selected: Color,
    pub accent: Color,
    /// The accent adjusted to be readable as text or an icon on a card.
    pub accent_text: Color,
    /// Text on an accent fill.
    pub on_accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub danger: Color,
    pub hair: f32,
    pub dark: bool,
}

/// WCAG contrast ratio of two opaque colours.
pub fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance() + 0.05, b.luminance() + 0.05);
    a.max(b) / a.min(b)
}

/// `tone`, moved away from `surface` in lightness until it reaches `target` contrast on it.
fn readable(surface: Color, tone: Lch, target: f32, dark: bool) -> Color {
    let (mut l, c, h) = tone;
    let step = if dark { 0.01 } else { -0.01 };
    let mut color = oklch(l, c, h);
    while contrast(color, surface) < target && (0.0..=1.0).contains(&l) {
        l += step;
        color = oklch(l, c, h);
    }
    color
}

impl Paint {
    pub fn from_settings(s: &Settings, accent_index: usize, scale: f32) -> Self {
        Self::new(scheme(&s.theme), s.dark_mode, accent_index, s.high_contrast, scale)
    }

    pub fn new(scheme: &Scheme, dark: bool, accent_index: usize, high: bool, scale: f32) -> Self {
        let Tones { bg: (l, c, h), fg: (fg_l, fg_c, fg_h) } = if dark { scheme.dark } else { scheme.light };
        let ink = oklch(fg_l, fg_c, fg_h);
        let boost = if high { 2.2 } else { 1.0 };
        let wash = |a: f32| ink.alpha((a * boost).min(1.0));

        let bg = oklch(l, c, h);
        let (sidebar, card, raised) = if dark {
            (oklch(l - 0.022, c, h), oklch(l + 0.028, c, h), oklch(l + 0.125, c, h))
        } else {
            let card = oklch((l + 0.045).min(0.995), c * 0.35, h);
            (oklch(l - 0.020, c, h), card, card)
        };
        // The hardest surface to read on: the lightest in dark mode, the darkest in light mode.
        let worst = if dark { card } else { sidebar };
        let (primary, secondary, tertiary) = if high { (13.0, 9.0, 7.0) } else { (10.0, 6.0, 4.6) };
        let start = if dark { l + 0.3 } else { l - 0.2 };

        let (dark_tone, light_tone) = ACCENT_TONES[accent_index % ACCENT_TONES.len()];
        let (al, ac, ah) = if dark { dark_tone } else { light_tone };
        let accent_tone = (al, ac * scheme.vivid, ah);
        let accent = readable(card, accent_tone, 3.0, dark);
        let status = |dark_l: f32, light_l: f32, c: f32, h: f32| {
            readable(worst, (if dark { dark_l } else { light_l }, c, h), 4.6, dark)
        };

        Self {
            t: Theme {
                bg,
                card,
                card_border: wash(if dark { 0.075 } else { 0.11 }),
                text: readable(worst, (fg_l, fg_c * 0.5, fg_h), primary, dark),
                text_secondary: readable(worst, (start, fg_c * 0.5, fg_h), secondary, dark),
                separator: wash(if dark { 0.065 } else { 0.09 }),
                control_track: wash(if dark { 0.075 } else { 0.08 }),
                control_off: wash(if dark { 0.17 } else { 0.22 }),
                indicator: raised,
                knob: oklch(0.985, 0.0, 0.0),
                hover: wash(0.05),
                press: wash(0.09),
                shadow: Color::BLACK.alpha(if dark { 0.22 } else { 0.07 }),
                shadow_soft: Color::BLACK.alpha(if dark { 0.12 } else { 0.04 }),
                edge: Color::BLACK.alpha(if dark { 0.25 } else { 0.12 }),
                knob_shadow: Color::BLACK.alpha(0.25),
            },
            sidebar,
            raised,
            text_tertiary: readable(worst, (start, fg_c * 0.4, fg_h), tertiary, dark),
            selected: wash(if dark { 0.10 } else { 0.09 }),
            accent,
            accent_text: readable(worst, accent_tone, 4.6, dark),
            on_accent: if accent.luminance() > 0.22 { oklch(0.18, 0.02, h) } else { Color::WHITE },
            ok: status(0.78, 0.52, 0.13, 148.0),
            warn: status(0.80, 0.56, 0.12, 75.0),
            danger: status(0.71, 0.54, 0.16, 22.0),
            hair: 1.0 / scale.max(1.0),
            dark,
        }
    }

    /// The colour of accent `i` in this theme and appearance, for swatches.
    pub fn swatch(scheme: &Scheme, dark: bool, i: usize) -> Color {
        let (d, l) = ACCENT_TONES[i];
        let (l, c, h) = if dark { d } else { l };
        oklch(l, c * scheme.vivid, h)
    }

    /// The fill for a 0..1 usage level: accent until it needs attention.
    pub fn level(&self, ratio: f32) -> Color {
        match ratio {
            r if r >= 0.9 => self.danger,
            r if r >= 0.75 => self.warn,
            _ => self.accent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every readable tone keeps its contrast on every surface, in every theme and appearance.
    #[test]
    fn text_is_readable_in_every_theme() {
        for scheme in &SCHEMES {
            for dark in [true, false] {
                for high in [true, false] {
                    for (accent, (accent_name, _)) in ACCENTS.iter().enumerate() {
                        let p = Paint::new(scheme, dark, accent, high, 1.0);
                        for (surface, on) in [("sidebar", p.sidebar), ("bg", p.t.bg), ("card", p.t.card)] {
                            for (name, color, min) in [
                                ("text", p.t.text, 7.0),
                                ("secondary", p.t.text_secondary, 4.5),
                                ("tertiary", p.text_tertiary, 4.5),
                                ("accent_text", p.accent_text, 4.5),
                                ("ok", p.ok, 4.5),
                                ("warn", p.warn, 4.5),
                                ("danger", p.danger, 4.5),
                            ] {
                                let got = contrast(color, on);
                                assert!(got >= min, "{} dark={dark} {name} on {surface}: {got:.2}", scheme.slug);
                            }
                        }
                        let got = contrast(p.on_accent, p.accent);
                        assert!(got >= 4.5, "{} dark={dark} label on {}: {got:.2}", scheme.slug, accent_name);
                    }
                }
            }
        }
    }
}

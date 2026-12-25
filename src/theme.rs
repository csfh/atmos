//! Colour, type and shape tokens.
//!
//! The window wears the active Omarchy theme: neutrals are OKLCH ladders seeded from the background
//! and foreground in its `colors.toml`, and controls take its accent. Overlays are authored for sRGB blending, which is how Rune windows blend by
//! default. (`rune::tok::theme` is authored for linear light, where they come out too faint.)

use rune::color::{hex, srgb_decode};
use rune::tok::{Family, TextStyle, Theme, space};
use rune::{Color, oklch};

use crate::metrics::AppearanceThemesRow;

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

/// Lightness, chroma and hue.
type Lch = (f32, f32, f32);

/// What a theme says about its look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    background: Lch,
    foreground: Lch,
    accent: Lch,
}

/// Before any theme has been read.
impl Default for Palette {
    fn default() -> Palette {
        Palette { background: (0.226, 0.021, 280.0), foreground: (0.846, 0.061, 275.0), accent: (0.720, 0.132, 264.0) }
    }
}

impl Palette {
    /// The one of an installed theme.
    pub fn of(theme: &AppearanceThemesRow) -> Palette {
        let colors = [("background", &theme.background), ("foreground", &theme.foreground), ("accent", &theme.accent)];
        Palette::from(colors.iter().filter_map(|(name, value)| Some((*name, value.as_deref()?))))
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

fn lch(color: Color) -> Lch {
    let [l, a, b, _] = color.to_oklab();
    (l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// The colors of a chart's lines on a dark and on a light page, in this order. Neighbours stay
/// apart for color-blind readers.
const SERIES: [[&str; 4]; 2] =
    [["#338ced", "#e76624", "#00a888", "#d28e05"], ["#257de0", "#f47230", "#00b894", "#f2a600"]];

/// How many lines a chart can tell apart.
pub const LINES: usize = SERIES[0].len();

/// Everything a component needs to paint itself.
#[derive(Clone, Copy)]
pub struct Paint {
    pub t: Theme,
    /// The control that shows a focus ring of its own accord, as `kit::named` has it.
    pub ringed: Option<u64>,
    pub sidebar: Color,
    /// Buttons, the segmented thumb and anything else sitting on a card.
    pub raised: Color,
    /// What floats over the page. As high as `raised` if what is read on it allows.
    pub menu: Color,
    /// Quiet text on a button. What is quiet on a card would sink into it.
    pub text_raised: Color,
    pub text_tertiary: Color,
    /// Of a chart, see [`Paint::series`].
    lines: [Color; LINES],
    /// The fill of a level that is high, and of one that is nearly full. Stronger colors than `warn`
    /// and `danger`, which are for text and pale in a muted theme.
    levels: [Color; 2],
    /// What a slider's knob runs in. Quieter than a switch that is off, or in a muted theme the filled
    /// part would not stand out from it. The knob and the number say where it is.
    pub groove: Color,
    /// The scroll bar, and while the pointer is on it.
    pub scroll_bar: [Color; 2],
    /// The active sidebar row.
    pub selected: Color,
    pub accent: Color,
    /// The accent adjusted to be readable as text or an icon on a card.
    pub accent_text: Color,
    /// Text on an accent fill.
    pub on_accent: Color,
    /// An icon on an accent fill. As the knob of a switch where that stands out enough, which takes less
    /// than text does.
    pub icon_on_accent: Color,
    /// The knob of a switch that is on.
    pub knob_on: Color,
    /// The ring around what has the keyboard: a muted accent that still stands out everywhere.
    pub ring: Color,
    pub ok: Color,
    /// Dots that say how things are, by themselves on the page. They take less contrast than text, and in a
    /// light theme the color of text would look black.
    pub ok_dot: Color,
    pub warn_dot: Color,
    pub warn: Color,
    pub danger: Color,
    /// The same on a menu, for what takes something away.
    pub danger_menu: Color,
    /// The fill of a button that destroys something, and the ring of a field that is typed in though
    /// something is wrong with it. `danger` is for text, and pale in a muted theme.
    pub danger_fill: Color,
    /// Text on a danger fill.
    pub on_danger: Color,
    /// Text fields: what they are filled with, and their edge.
    pub field: Color,
    pub field_edge: Color,
    /// How much of its color the ring around a text field has. The edge within it has all of it.
    pub halo: f32,
    /// What stands in for a reading, at its strongest. It pulses down to half of that, which has to show too.
    pub blank: Color,
    /// The shadow of what floats over the page.
    pub lift: Color,
    pub hair: f32,
    /// Around what is filled only in part, such as a meter. In high contrast alone: see `Paint::track`.
    track_edge: Option<Color>,
    pub dark: bool,
    /// How round corners are, of what they are in [`radius`].
    round: f32,
}

/// WCAG contrast ratio of two opaque colours.
pub fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance() + 0.05, b.luminance() + 0.05);
    a.max(b) / a.min(b)
}

/// How strong the color of danger is behind words in it.
const DANGER_WASH: f32 = 0.10;

/// `over` on top of the opaque `under`, blended as the window does.
pub fn laid(over: Color, under: Color) -> Color {
    let [r, g, b, a] = rune::color::over(over.premul_srgb(1.0), under.premul_srgb(1.0));
    Color { r: srgb_decode(r), g: srgb_decode(g), b: srgb_decode(b), a }
}

/// `ink`, as transparent as it can be and still stand out from each of the surfaces it is laid on.
fn outline(ink: Color, surfaces: &[Color], target: f32) -> Color {
    let clear = |a: f32| surfaces.iter().all(|&s| contrast(laid(ink.alpha(a), s), s) >= target);
    let percent = (1..100).find(|&percent| clear(percent as f32 / 100.0)).unwrap_or(100);
    ink.alpha(percent as f32 / 100.0)
}

/// `tone`, moved away from the surfaces in lightness until it has the contrast that each asks for.
fn readable(on: &[(Color, f32)], tone: Lch, dark: bool) -> Color {
    let (mut l, c, h) = tone;
    let step = if dark { 0.01 } else { -0.01 };
    let mut color = oklch(l, c, h);
    while on.iter().any(|&(surface, target)| contrast(color, surface) < target) && (0.0..=1.0).contains(&l) {
        l += step;
        color = oklch(l, c, h);
    }
    color
}

/// `ink`, or if that is hard to read on `fill`, black or white.
fn label(fill: Color, ink: Color) -> Color {
    let better = if contrast(Color::BLACK, fill) > contrast(Color::WHITE, fill) { Color::BLACK } else { Color::WHITE };
    if contrast(ink, fill) >= TEXT { ink } else { better }
}

/// What WCAG asks of text, and of icons, controls and the focus ring. A little more, as colors are
/// rounded to be shown.
const TEXT: f32 = 4.52;
const PART: f32 = 3.02;

impl Paint {
    /// With corners that go with those of the desktop's windows, which are this round.
    pub fn rounded(self, windows: f32) -> Self {
        /// Beyond this a button is a pill, and what is in the corner of a card is cut off.
        const MOST: f32 = 10.0;
        Self { round: windows.clamp(0.0, MOST) / radius::WINDOWS, ..self }
    }

    /// Of something that is drawn with corners like this one's.
    pub fn round_as(self, other: Paint) -> Self {
        Self { round: other.round, ..self }
    }

    /// A corner that has this radius where windows are as round as usual, and is square where they are.
    /// Not for what is round by nature: switches, knobs, dots, and levels.
    pub fn corner(&self, radius: f32) -> f32 {
        radius * self.round
    }

    /// For a control that can't have the focus.
    pub fn unringed(self) -> Self {
        Self { ringed: None, ..self }
    }

    /// Around a banner in this color. In high contrast it is as strong as around a card.
    pub fn edge(&self, color: Color) -> Color {
        self.track_edge.unwrap_or(color.alpha(0.4))
    }

    /// The filled part of a slider that has no effect for now, and the edge of its knob: what is off, as it looks on
    /// the groove. It is solid, so that it is the same on the knob.
    pub fn at_rest(&self) -> Color {
        laid(self.t.control_off, laid(self.groove, self.t.card))
    }

    /// The highlight in a menu of what takes something away.
    pub fn danger_wash(&self) -> Color {
        self.danger.alpha(DANGER_WASH)
    }

    /// Whether this is for high contrast, where everything has an edge that can be seen by itself.
    pub fn strong(&self) -> bool {
        self.track_edge.is_some()
    }

    /// A button that is only its word. In high contrast it has an edge as the others do, or beside other words
    /// it would seem to be one of them.
    pub fn quiet(&self, el: rune::El) -> rune::El {
        if self.strong() { el.border(self.hair, self.t.card_border) } else { el }
    }

    /// How far such a button reaches out of its row, so that its word ends where the others do. Its edge, if
    /// it has one, ends there itself.
    pub fn quiet_reach(&self) -> f32 {
        if self.strong() { 0.0 } else { space::S2 }
    }

    /// The ground of a meter, or of several to choose from. It is faint, so in high contrast it has
    /// an edge that says how far it goes.
    pub fn track(&self, el: rune::El) -> rune::El {
        let el = el.fill(self.t.control_track);
        match self.track_edge {
            Some(edge) => el.border(self.hair, edge),
            None => el,
        }
    }

    pub fn new(palette: Palette, high: bool, scale: f32) -> Self {
        let Palette { background: (l, c, h), foreground: (fg_l, fg_c, fg_h), accent: accent_tone } = palette;
        let dark = palette.dark();
        // Room for the sidebar below black, and for the page above white.
        let l = if dark { l.max(0.03) } else { l };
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
        // Not stronger in high contrast: what is chosen would sink into it.
        let control_track = ink.alpha(if dark { 0.075 } else { 0.08 });
        // On a nearly black page that step is too small to see on a track.
        let raised = if dark { readable(&[(laid(control_track, card), 1.2)], (l + 0.125, c, h), dark) } else { raised };
        // The hardest surface to read on: the lightest in dark mode, the darkest in light mode.
        let worst = if dark { card } else { sidebar };
        let (primary, secondary, tertiary) = if high { (13.0, 9.0, 7.0) } else { (10.0, 6.0, 4.6) };
        let start = if dark { l + 0.3 } else { l - 0.2 };

        let text_secondary = readable(&[(worst, secondary)], (start, fg_c * 0.5, fg_h), dark);
        // A menu has fields and hints, which would sink into it if it were as high as a button.
        let menu = if dark {
            let read = |menu: Color| contrast(text_secondary, laid(control_track, menu)) >= TEXT;
            let lower = |i: i16| oklch(l + 0.125 - f32::from(i) * 0.005, c, h);
            if read(raised) { raised } else { (0..20).map(lower).find(|&menu| read(menu)).unwrap_or(card) }
        } else {
            card
        };
        // A little stronger in high contrast. As strong as other washes it would drown what is on it.
        let selected = ink.alpha(if dark { 0.10 } else { 0.09 } + if high { 0.04 } else { 0.0 });
        let chosen = laid(selected, card);

        let accent = readable(&[(card, 3.0), (bg, PART), (laid(control_track, card), PART)], accent_tone, dark);
        // The bar that asks whether to keep a change.
        let question = laid(accent.alpha(0.14), bg);
        let (accent_l, accent_c, accent_h) = accent_tone;
        // On the pages and in a row that search led to, and as an icon in what floats.
        let open = laid(selected, sidebar);
        let told = [(worst, 4.6), (chosen, TEXT), (open, TEXT), (menu, PART), (question, TEXT)];
        let status = |dark_l: f32, light_l: f32, c: f32, h: f32| {
            readable(&told, (if dark { dark_l } else { light_l }, c, h), dark)
        };
        let dot = |dark_l: f32, light_l: f32, c: f32, h: f32| {
            readable(&[(bg, PART), (laid(wash(0.09), bg), PART)], (if dark { dark_l } else { light_l }, c, h), dark)
        };

        let knob = oklch(0.985, 0.0, 0.0);
        let on_accent = label(accent, if accent.luminance() > 0.22 { oklch(0.18, 0.02, h) } else { Color::WHITE });

        let warn = status(0.80, 0.56, 0.12, 75.0);
        let warn_dot = dot(0.80, 0.68, 0.15, 65.0);
        // The one that says that atmosd is gone.
        let strip = laid(warn_dot.alpha(0.12), bg);
        let danger = status(0.71, 0.54, 0.16, 22.0);
        let danger_menu = readable(
            &[(menu, TEXT), (laid(danger.alpha(DANGER_WASH), menu), TEXT)],
            (if dark { 0.71 } else { 0.54 }, 0.16, 22.0),
            dark,
        );
        let danger_fill = readable(&[(card, PART)], (0.54, 0.2, 25.0), dark);

        Self {
            ringed: None,
            t: Theme {
                bg,
                card,
                // In high contrast every control and card has an edge that can be seen by itself.
                card_border: if high {
                    outline(ink, &[sidebar, bg, card, raised], 3.0)
                } else {
                    ink.alpha(if dark { 0.075 } else { 0.11 })
                },
                text: readable(&[(worst, primary)], (fg_l, fg_c * 0.5, fg_h), dark),
                text_secondary,
                separator: wash(if dark { 0.065 } else { 0.09 }),
                control_track,
                control_off: outline(ink, &[card], if high { 3.2 } else { PART }),
                indicator: raised,
                knob,
                hover: wash(0.05),
                press: wash(0.09),
                shadow: Color::BLACK.alpha(if dark { 0.22 } else { 0.07 }),
                shadow_soft: Color::BLACK.alpha(if dark { 0.12 } else { 0.04 }),
                edge: Color::BLACK.alpha(if dark { 0.25 } else { 0.12 }),
                knob_shadow: Color::BLACK.alpha(0.25),
            },
            sidebar,
            raised,
            menu,
            lines: SERIES[usize::from(!dark)].map(|line| {
                let tone = hex(line).map_or(accent_tone, lch);
                readable(&[(card, PART), (laid(control_track, card), PART)], tone, dark)
            }),
            levels: [(0.75, 0.62, 0.15, 75.0), (0.62, 0.54, 0.2, 25.0)].map(|(dark_l, light_l, c, h)| {
                let tone = (if dark { dark_l } else { light_l }, c, h);
                readable(&[(card, PART), (laid(control_track, card), PART)], tone, dark)
            }),
            groove: if high { outline(ink, &[card], 3.2) } else { ink.alpha(if dark { 0.17 } else { 0.22 }) },
            scroll_bar: if high { [0.6, 0.85] } else { [0.3, 0.5] }.map(|strong| ink.alpha(strong)),
            text_raised: readable(
                &[(worst, secondary), (laid(wash(0.05), raised), TEXT)],
                (start, fg_c * 0.5, fg_h),
                dark,
            ),
            text_tertiary: readable(&[(worst, tertiary)], (start, fg_c * 0.4, fg_h), dark),
            selected,
            accent,
            accent_text: readable(
                &[(worst, 4.6), (laid(selected, menu), TEXT), (laid(selected, sidebar), TEXT)],
                accent_tone,
                dark,
            ),
            on_accent,
            icon_on_accent: if contrast(knob, accent) >= PART { knob } else { on_accent },
            // White, unless it would get lost on a pale accent.
            knob_on: if contrast(knob, accent) < if high { 3.0 } else { 2.0 } { on_accent } else { knob },
            ring: readable(
                &[(worst, if high { 4.5 } else { 3.0 }), (menu, PART), (question, PART), (strip, PART)],
                ((l + accent_l) / 2.0, accent_c, accent_h),
                dark,
            ),
            ok: status(0.78, 0.52, 0.13, 148.0),
            ok_dot: dot(0.78, 0.66, 0.18, 148.0),
            warn_dot,
            warn,
            danger,
            danger_menu,
            danger_fill,
            on_danger: label(danger_fill, Color::WHITE),
            // Gray on a light card it would look switched off.
            field: if dark { control_track } else { card },
            field_edge: if high {
                // It lies on the field, and has to stand out from what is around that as well.
                outline(ink, &[sidebar, bg, card, raised], 3.8)
            } else {
                ink.alpha(if dark { 0.14 } else { 0.22 })
            },
            halo: if high { 1.0 } else { 0.4 },
            blank: ink.alpha(0.13),
            lift: Color::BLACK.alpha(if dark { 0.36 } else { 0.13 }),
            track_edge: high.then(|| outline(ink, &[sidebar, bg, card, raised], 3.0)),
            hair: if high { 1.0 } else { 1.0 / scale.max(1.0) },
            dark,
            round: 1.0,
        }
    }

    /// What to lay over `fill` while it is hovered and while it is pressed, with `ink` on it. The
    /// fill gives way to the page a little, or away from the ink where that would wash it out.
    pub fn shades(&self, fill: Color, ink: Color) -> (Color, Color) {
        let paler = (self.t.bg.alpha(0.12), self.t.bg.alpha(0.17));
        let readable = contrast(ink, laid(paler.1, fill)) >= TEXT && contrast(ink, laid(paler.0, fill)) >= TEXT;
        let away = if ink.luminance() < fill.luminance() { Color::WHITE } else { Color::BLACK };
        if readable { paler } else { (away.alpha(0.14), away.alpha(0.22)) }
    }

    /// The color of a chart's line `i`, below [`LINES`].
    pub fn series(&self, i: usize) -> Color {
        self.lines[i % LINES]
    }

    /// The fill for a battery with this much of 1 left, which needs attention as it runs down.
    pub fn charge(&self, left: f32, running_down: bool) -> Color {
        match left {
            r if running_down && r <= 0.1 => self.levels[1],
            r if running_down && r <= 0.2 => self.levels[0],
            _ => self.accent,
        }
    }

    /// The fill for a 0..1 usage level: accent until it needs attention.
    pub fn level(&self, ratio: f32) -> Color {
        match ratio {
            r if r >= 0.9 => self.levels[1],
            r if r >= 0.75 => self.levels[0],
            _ => self.accent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every readable tone keeps its contrast on every surface, in themes of every kind.
    /// Measured in a window: a segmented control's track and thumb in Nord.
    #[test]
    fn colors_are_laid_over_each_other_as_the_window_does() {
        let colors = [("background", "#2e3440"), ("foreground", "#d8dee9"), ("accent", "#81a1c1")];
        let p = Paint::new(Palette::from(colors.into_iter()), false, 1.0);
        let (track, seen) = (laid(p.t.control_track, p.t.card), hex("#414753").unwrap());
        // As near as the window's rounding to whole steps allows.
        for (ours, windows) in [(track.r, seen.r), (track.g, seen.g), (track.b, seen.b)] {
            assert!((ours - windows).abs() < 0.004, "{} is not #414753", track.hex());
        }
        assert_eq!(p.raised.hex(), "#4f5562ff");
    }

    #[test]
    fn text_is_readable_in_every_theme() {
        let themes = [
            ("retro 82", "#05182e", "#f6dcac", "#faa968"),
            ("catppuccin", "#1e1e2e", "#cdd6f4", "#89b4fa"),
            ("nord", "#2e3440", "#d8dee9", "#81a1c1"),
            ("latte", "#eff1f5", "#4c4f69", "#1e66f5"),
            ("rose pine dawn", "#faf4ed", "#575279", "#56949f"),
            ("black", "#000000", "#ffffff", "#ffffff"),
            ("white", "#ffffff", "#000000", "#000000"),
            ("a dark accent", "#101010", "#bbbbbb", "#222244"),
        ];
        for (theme, background, foreground, accent) in themes {
            let palette =
                Palette::from([("background", background), ("foreground", foreground), ("accent", accent)].into_iter());
            assert_eq!(palette.dark(), hex(background).unwrap().luminance() < 0.2, "{theme}");
            for high in [true, false] {
                let p = Paint::new(palette, high, 1.0);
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
                        assert!(got >= min, "{theme} {name} on {surface}: {got:.2}");
                    }
                }
                for (surface, on) in [("sidebar", p.sidebar), ("bg", p.t.bg), ("card", p.t.card)] {
                    let got = contrast(p.ring, on);
                    assert!(got >= 2.95, "{theme} focus ring on {surface}: {got:.2}");
                }
                let chosen = contrast(p.raised, laid(p.t.control_track, p.t.card));
                assert!(chosen >= 1.12, "{theme} the chosen one of several, high {high}: {chosen:.2}");
                for (name, edge) in [("a", p.accent), ("a resting", p.at_rest())] {
                    let got = contrast(laid(edge, p.t.card), p.t.card);
                    assert!(got >= 3.0, "{theme} edge of the knob of {name} slider, high {high}: {got:.2}");
                }
                let knob = contrast(p.knob_on, p.accent);
                assert!(knob >= if high { 3.0 } else { 2.0 }, "{theme} knob of a switch that is on: {knob:.2}");
                if high {
                    let (edge, off) = (p.t.card_border, p.t.control_off);
                    for (name, line, on) in [
                        ("field", edge, p.sidebar),
                        ("card", edge, p.t.bg),
                        ("button", edge, p.t.card),
                        ("menu", edge, p.raised),
                        ("switch", off, p.t.card),
                    ] {
                        let got = contrast(laid(line, on), on);
                        assert!(got >= 3.0, "{theme} edge of a {name}: {got:.2}");
                    }
                    let knob = contrast(p.t.knob, laid(off, p.t.card));
                    assert!(knob >= 3.0, "{theme} knob of a switch that is off: {knob:.2}");
                }
                for (when, blank, min) in
                    [("first", p.blank, 1.2), ("at its faintest", p.blank.alpha(p.blank.a / 2.0), 1.09)]
                {
                    let got = contrast(laid(blank, p.t.card), p.t.card);
                    assert!(got >= min, "{theme} placeholder {when}: {got:.3}");
                }
                for (place, on) in [("sidebar", p.sidebar), ("card", p.t.card)] {
                    let fill = laid(p.field, on);
                    let edge = laid(p.field_edge, fill);
                    // A white field on a gray sidebar is seen by itself.
                    let (edge, min) = match high {
                        true => (contrast(edge, on), 3.0),
                        false => (contrast(edge, on).max(contrast(edge, fill)), 1.3),
                    };
                    assert!(edge >= min, "{theme} edge of a field on the {place}: {edge:.2}");
                    let typed = contrast(p.accent, fill);
                    assert!(typed >= 3.0, "{theme} edge of a field that is typed in, on the {place}: {typed:.2}");
                }
                // What is left of a meter is to be seen in high contrast, and has no edge otherwise.
                assert_eq!(p.track_edge.is_some(), high);
                for on in [p.t.card, p.t.bg] {
                    let edge = p.track_edge.map_or(3.0, |edge| contrast(laid(edge, on), on));
                    assert!(edge >= 3.0, "{theme} edge of a meter: {edge:.2}");
                }
                let icon = contrast(p.icon_on_accent, p.accent);
                assert!(icon >= 3.0, "{theme} icon on the accent: {icon:.2}");
                // One of the two is black and the other white only where white is too faint for an icon.
                let alike = p.icon_on_accent == p.knob_on || contrast(p.t.knob, p.accent) < PART;
                assert!(alike, "{theme} an icon on the accent is not as the knob of a switch");
                let got = contrast(p.on_accent, p.accent);
                assert!(got >= 4.4, "{theme} label on the accent: {got:.2}");
                for (name, fill, ink) in [("accent", p.accent, p.on_accent), ("danger", p.danger_fill, p.on_danger)] {
                    let (hover, press) = p.shades(fill, ink);
                    for (state, over) in [("hovered", hover), ("pressed", press)] {
                        let now = laid(over, fill);
                        let (label, seen) = (contrast(ink, now), contrast(fill, now));
                        assert!(label >= 4.4, "{theme} label on the {state} {name}: {label:.2}");
                        assert!(seen >= 1.08, "{theme} {state} {name} looks like it does at rest: {seen:.2}");
                    }
                }
            }
        }
    }

    /// What the window draws on what, how much they contrast, and how much they must: 4.5 for text,
    /// 3 for icons, controls and the focus ring.
    fn drawn(p: &Paint) -> Vec<(String, f32, f32)> {
        let plain = [("sidebar", p.sidebar), ("page", p.t.bg), ("card", p.t.card), ("menu", p.menu)];
        let mut surfaces: Vec<(String, Color)> = plain.map(|(name, color)| (name.to_string(), color)).into();
        for (name, color) in plain {
            for (state, wash) in [("selected", p.selected), ("hovered", p.t.hover), ("field", p.t.control_track)] {
                surfaces.push((format!("{state} {name}"), laid(wash, color)));
            }
        }
        surfaces.push(("button".into(), p.raised));
        surfaces.push(("hovered button".into(), laid(p.t.hover, p.raised)));
        surfaces.push(("warning row".into(), laid(p.warn_dot.alpha(0.12), p.t.card)));
        surfaces.push(("question".into(), laid(p.accent.alpha(0.14), p.t.bg)));
        surfaces.push(("strip".into(), laid(p.warn_dot.alpha(0.12), p.t.bg)));

        let mut all = Vec::new();
        let mut on = |what: &str, color: Color, min: f32, places: &[&str]| {
            for (name, surface) in &surfaces {
                if places.is_empty() || places.contains(&name.as_str()) {
                    all.push((format!("{what} on {name}"), contrast(laid(color, *surface), *surface), min));
                }
            }
        };
        on("text", p.t.text, 4.5, &[]);
        let read = ["sidebar", "page", "card", "menu", "selected sidebar", "selected card", "hovered card"];
        on("secondary", p.t.text_secondary, 4.5, &read);
        on(
            "secondary",
            p.t.text_secondary,
            4.5,
            &["field sidebar", "field card", "field menu", "warning row", "question", "strip"],
        );
        on("raised", p.text_raised, 4.5, &["button", "hovered button"]);
        on("secondary icon", p.t.text_secondary, 3.0, &["button", "hovered button", "hovered menu"]);
        on("tertiary", p.text_tertiary, 4.5, &["sidebar", "page", "card"]);
        on("tertiary icon", p.text_tertiary, 3.0, &["selected sidebar", "hovered card"]);
        // The letters that a search has found.
        on(
            "accent",
            p.accent_text,
            4.5,
            &["sidebar", "card", "menu", "selected sidebar", "selected menu", "field card"],
        );
        on(
            "accent icon",
            p.accent_text,
            3.0,
            &["page", "hovered page", "selected sidebar", "selected menu", "field card"],
        );
        on("danger", p.danger, 4.5, &["page", "card", "selected card", "selected sidebar", "question"]);
        on("danger icon", p.danger, 3.0, &["menu"]);
        on("danger fill", p.danger_fill, 3.0, &["card"]);
        on("warn", p.warn, 4.5, &["card", "selected card"]);
        on("ok", p.ok, 4.5, &["card", "selected card"]);
        on("ok dot", p.ok_dot, 3.0, &["page", "hovered page"]);
        on("warn dot", p.warn_dot, 3.0, &["page", "hovered page"]);
        on("ok icon", p.ok, 3.0, &["menu", "hovered card"]);
        on("ring", p.ring, 3.0, &["sidebar", "page", "card", "menu", "question", "strip"]);
        on("accent", p.accent, 3.0, &["page", "card", "field card"]);
        on("track", p.t.control_off, 3.0, &["card"]);
        all.push(("danger on menu".into(), contrast(p.danger_menu, p.menu), 4.5));
        let lit = laid(p.danger_wash(), p.menu);
        all.push(("danger on its highlight".into(), contrast(p.danger_menu, lit), 4.5));
        for (name, fill, ink) in [("accent", p.accent, p.on_accent), ("danger", p.danger_fill, p.on_danger)] {
            let (hover, press) = p.shades(fill, ink);
            for (state, over) in [("", Color::TRANSPARENT), ("hovered ", hover), ("pressed ", press)] {
                all.push((format!("label on {state}{name}"), contrast(ink, laid(over, fill)), 4.5));
            }
        }
        all
    }

    /// Palettes of Omarchy themes that are hard in some way, and the one before any is read.
    #[test]
    fn what_is_drawn_stands_out_in_every_theme() {
        let themes = [
            ("everforest", "#2d353b", "#d3c6aa", "#7fbbb3"),
            ("nord", "#2e3440", "#d8dee9", "#81a1c1"),
            ("starship", "#1c1c1e", "#f5f5f7", "#ff9f0a"),
            ("mushrooms", "#121212", "#ffffff", "#7675d2"),
            ("solitude", "#101315", "#cacccc", "#798186"),
            ("anduril bluechip", "#0a0b0c", "#d6d4cd", "#3d7bff"),
            ("lumon", "#16242d", "#d6e2ee", "#8bc9eb"),
            ("vantablack", "#000000", "#ffffff", "#8d8d8d"),
            ("roman republic", "#f6efe0", "#2b241c", "#3d5c9a"),
            ("dazzle dawn", "#f5f1ea", "#111111", "#00c2ee"),
            ("flexoki light", "#fffcf0", "#100f0f", "#205ea6"),
            ("white", "#ffffff", "#000000", "#6e6e6e"),
        ];
        let read = |(name, background, foreground, accent): (&'static str, _, _, _)| {
            let colors = [("background", background), ("foreground", foreground), ("accent", accent)];
            (name, Palette::from(colors.into_iter()))
        };
        for (theme, palette) in themes.map(read).into_iter().chain([("no theme", Palette::default())]) {
            for high in [false, true] {
                let p = Paint::new(palette, high, 1.0);
                for (pair, got, min) in drawn(&p) {
                    assert!(got >= min, "{theme}, high {high}: {pair} has {got:.2} of {min}");
                }
                // The filled part of a slider is told from the rest of it.
                let filled = contrast(p.accent, laid(p.groove, p.t.card));
                assert!(high || filled >= 1.5, "{theme}: a slider's filled part has {filled:.2} against the rest");
                // Also of one that has no effect for now.
                let resting = contrast(p.at_rest(), laid(p.groove, p.t.card));
                assert!(resting >= 1.5, "{theme}, high {high}: a resting slider has {resting:.2} against the rest");
                // The lines of a chart are seen on it, and still told apart. So are full levels.
                let plot = laid(p.t.control_track, p.t.card);
                for ratio in [0.1, 0.8, 1.0] {
                    let got = contrast(p.level(ratio), plot);
                    assert!(got >= 3.0, "{theme}, high {high}: a level of {ratio} has {got:.2}");
                }
                for i in 0..LINES {
                    let (line, next) = (p.series(i), p.series((i + 1) % LINES));
                    let got = contrast(line, plot).min(contrast(line, p.t.card));
                    assert!(got >= PART, "{theme}, high {high}: line {i} has {got:.2} of {PART}");
                    let ([l, a, b, _], [m, c, d, _]) = (line.to_oklab(), next.to_oklab());
                    let apart = 100.0 * ((l - m).powi(2) + (a - c).powi(2) + (b - d).powi(2)).sqrt();
                    assert!(apart >= 15.0, "{theme}, high {high}: line {i} is {apart:.1} from the next");
                }
                // What floats still lies above the cards.
                let above = |surface: Color| contrast(surface, p.t.bg);
                assert!(!p.dark || above(p.menu) > above(p.t.card), "{theme}: a menu sinks into the page");
            }
        }
    }

    #[test]
    fn a_theme_without_its_colors_stays_readable() {
        assert_eq!(Palette::from([("accent", "#ff0000")].into_iter()), Palette::default());
        assert_eq!(Palette::from([("background", "what"), ("foreground", "#ffffff")].into_iter()), Palette::default());
    }
}

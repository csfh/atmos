//! The colors of everything the window draws, made from a palette.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use rune::color::hex;
use rune::tok::{Theme, space};
use rune::{Color, oklch};

use super::color::{Lch, PART, TEXT, contrast, label, laid, lch, outline, readable};
use super::palette::Palette;
use super::radius;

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
    pub(super) track_edge: Option<Color>,
    pub dark: bool,
    /// How round corners are, of what they are in [`radius`].
    round: f32,
    /// What it is made from, in short.
    made_from: u64,
}

/// Two that are equal by this paint the same.
impl Hash for Paint {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.made_from, self.round.to_bits(), self.ringed).hash(state);
    }
}

/// How strong the color of danger is behind words in it.
const DANGER_WASH: f32 = 0.10;

/// And that of a warning.
const WARN_WASH: f32 = 0.12;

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

    /// Behind what warns.
    pub fn warn_wash(&self) -> Color {
        self.warn_dot.alpha(WARN_WASH)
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

    /// The one of this palette. Those that were made last are remembered: finding colors that can be read takes many
    /// tries, and the window needs the same ones each time it is drawn.
    pub fn new(palette: Palette, high: bool, scale: f32) -> Self {
        /// The window has one, and each theme to choose from another.
        const MOST: usize = 64;
        thread_local!(static MADE: RefCell<HashMap<u64, Paint>> = RefCell::default());
        let mut hasher = DefaultHasher::new();
        (palette, high, scale.to_bits()).hash(&mut hasher);
        let made_from = hasher.finish();
        MADE.with_borrow_mut(|made| {
            if made.len() >= MOST && !made.contains_key(&made_from) {
                made.clear();
            }
            *made.entry(made_from).or_insert_with(|| Self { made_from, ..Self::make(palette, high, scale) })
        })
    }

    fn make(palette: Palette, high: bool, scale: f32) -> Self {
        let tones = Tones::of(palette, high);
        let Tones { dark, ink, accent: (accent_l, accent_c, accent_h), .. } = tones;
        let Tones { bg, sidebar, card, raised, control_track, selected, worst, .. } = tones;

        let t = tones.theme();
        let menu = tones.menu(t.text_secondary);
        let accent = tones.readable(&[(card, 3.0), (bg, PART), (laid(control_track, card), PART)], tones.accent);
        // The bar that asks whether to keep a change.
        let question = laid(accent.alpha(0.14), bg);
        // On the pages and in a row that search led to, and as an icon in what floats.
        let open = laid(selected, sidebar);
        let told = [(worst, 4.6), (laid(selected, card), TEXT), (open, TEXT), (menu, PART), (question, TEXT)];
        let status = |l: f32, c: f32, h: f32| tones.readable(&told, (l, c, h));
        let dot = |l: f32, c: f32, h: f32| tones.readable(&[(bg, PART), (laid(t.press, bg), PART)], (l, c, h));
        let on_card = |tone| tones.readable(&[(card, PART), (laid(control_track, card), PART)], tone);
        // What lies on another surface has to stand out from what is around that as well.
        let outlined = |least: f32| outline(ink, &[sidebar, bg, card, raised], least);

        let on_accent =
            label(accent, if accent.luminance() > 0.22 { oklch(0.18, 0.02, tones.page.2) } else { Color::WHITE });
        let warn_dot = dot(tones.by(0.80, 0.68), 0.15, 65.0);
        // The one that says that atmosd is gone.
        let strip = laid(warn_dot.alpha(WARN_WASH), bg);
        let danger = status(tones.by(0.71, 0.54), 0.16, 22.0);
        let washed = laid(danger.alpha(DANGER_WASH), menu);
        let danger_fill = tones.readable(&[(card, PART)], (0.54, 0.2, 25.0));

        Self {
            ringed: None,
            t,
            sidebar,
            raised,
            menu,
            lines: SERIES[usize::from(!dark)].map(|line| on_card(hex(line).map_or(tones.accent, lch))),
            levels: [on_card((tones.by(0.75, 0.62), 0.15, 75.0)), on_card((tones.by(0.62, 0.54), 0.2, 25.0))],
            groove: if high { outline(ink, &[card], 3.2) } else { ink.alpha(tones.by(0.17, 0.22)) },
            scroll_bar: if high { [0.6, 0.85] } else { [0.3, 0.5] }.map(|strong| ink.alpha(strong)),
            text_raised: tones.quiet(&[(worst, tones.contrasts()[1]), (laid(t.hover, raised), TEXT)], 0.5),
            text_tertiary: tones.quiet(&[(worst, tones.contrasts()[2])], 0.4),
            selected,
            accent,
            accent_text: tones.readable(&[(worst, 4.6), (laid(selected, menu), TEXT), (open, TEXT)], tones.accent),
            on_accent,
            icon_on_accent: if contrast(t.knob, accent) >= PART { t.knob } else { on_accent },
            // White, unless it would get lost on a pale accent.
            knob_on: if contrast(t.knob, accent) < if high { 3.0 } else { 2.0 } { on_accent } else { t.knob },
            ring: tones.readable(
                &[(worst, if high { 4.5 } else { 3.0 }), (menu, PART), (question, PART), (strip, PART)],
                (f32::midpoint(tones.page.0, accent_l), accent_c, accent_h),
            ),
            ok: status(tones.by(0.78, 0.52), 0.13, 148.0),
            ok_dot: dot(tones.by(0.78, 0.66), 0.18, 148.0),
            warn_dot,
            warn: status(tones.by(0.80, 0.56), 0.12, 75.0),
            danger,
            danger_menu: tones.readable(&[(menu, TEXT), (washed, TEXT)], (tones.by(0.71, 0.54), 0.16, 22.0)),
            danger_fill,
            on_danger: label(danger_fill, Color::WHITE),
            // Gray on a light card it would look switched off.
            field: if dark { control_track } else { card },
            field_edge: if high { outlined(3.8) } else { ink.alpha(tones.by(0.14, 0.22)) },
            halo: if high { 1.0 } else { 0.4 },
            blank: ink.alpha(0.13),
            lift: Color::BLACK.alpha(tones.by(0.36, 0.13)),
            track_edge: high.then(|| outlined(3.0)),
            hair: if high { 1.0 } else { 1.0 / scale.max(1.0) },
            dark,
            round: 1.0,
            made_from: 0,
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

/// What all other colors of a theme are found from.
struct Tones {
    dark: bool,
    high: bool,
    page: Lch,
    text: Lch,
    accent: Lch,
    /// The color of text, of which a little is laid over what stands out a little.
    ink: Color,
    bg: Color,
    sidebar: Color,
    card: Color,
    raised: Color,
    control_track: Color,
    selected: Color,
    /// The hardest surface to read on: the lightest in dark mode, the darkest in light mode.
    worst: Color,
}

impl Tones {
    fn of(palette: Palette, high: bool) -> Tones {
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
    fn by(&self, dark: f32, light: f32) -> f32 {
        if self.dark { dark } else { light }
    }

    /// How much the text, the quiet one and the quietest contrast.
    fn contrasts(&self) -> [f32; 3] {
        if self.high { [13.0, 9.0, 7.0] } else { [10.0, 6.0, 4.6] }
    }

    fn readable(&self, on: &[(Color, f32)], tone: Lch) -> Color {
        readable(on, tone, self.dark)
    }

    /// Text that is quieter than the usual, with this much of its color.
    fn quiet(&self, on: &[(Color, f32)], color: f32) -> Color {
        self.readable(on, (self.by(self.page.0 + 0.3, self.page.0 - 0.2), self.text.1 * color, self.text.2))
    }

    /// A menu has fields and hints, which would sink into it if it were as high as a button.
    fn menu(&self, hint: Color) -> Color {
        if !self.dark {
            return self.card;
        }
        let (l, c, h) = self.page;
        let read = |menu: Color| contrast(hint, laid(self.control_track, menu)) >= TEXT;
        let lower = |i: i16| oklch(l + 0.125 - f32::from(i) * 0.005, c, h);
        if read(self.raised) { self.raised } else { (0..20).map(lower).find(|&menu| read(menu)).unwrap_or(self.card) }
    }

    /// What Rune itself draws with.
    fn theme(&self) -> Theme {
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

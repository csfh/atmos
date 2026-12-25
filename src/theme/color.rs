//! Telling how well colors can be seen on each other, and moving them until they can.

use rune::color::srgb_decode;
use rune::{Color, oklch};

/// Lightness, chroma and hue.
pub(super) type Lch = (f32, f32, f32);

pub(super) fn lch(color: Color) -> Lch {
    let [l, a, b, _] = color.to_oklab();
    (l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// WCAG contrast ratio of two opaque colours.
pub fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance() + 0.05, b.luminance() + 0.05);
    a.max(b) / a.min(b)
}

/// `over` on top of the opaque `under`, blended as the window does.
pub fn laid(over: Color, under: Color) -> Color {
    let [r, g, b, a] = rune::color::over(over.premul_srgb(1.0), under.premul_srgb(1.0));
    Color { r: srgb_decode(r), g: srgb_decode(g), b: srgb_decode(b), a }
}

/// `ink`, as transparent as it can be and still stand out from each of the surfaces it is laid on.
pub(super) fn outline(ink: Color, surfaces: &[Color], target: f32) -> Color {
    let clear = |a: f32| surfaces.iter().all(|&s| contrast(laid(ink.alpha(a), s), s) >= target);
    let percent = (1..100).find(|&percent| clear(percent as f32 / 100.0)).unwrap_or(100);
    ink.alpha(percent as f32 / 100.0)
}

/// `tone`, moved away from the surfaces in lightness until it has the contrast that each asks for.
pub(super) fn readable(on: &[(Color, f32)], tone: Lch, dark: bool) -> Color {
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
pub(super) fn label(fill: Color, ink: Color) -> Color {
    let better = if contrast(Color::BLACK, fill) > contrast(Color::WHITE, fill) { Color::BLACK } else { Color::WHITE };
    if contrast(ink, fill) >= TEXT { ink } else { better }
}

/// What WCAG asks of text, and of icons, controls and the focus ring. A little more, as colors are
/// rounded to be shown.
pub(super) const TEXT: f32 = 4.52;
pub(super) const PART: f32 = 3.02;

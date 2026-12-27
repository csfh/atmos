//! Buttons.

use rune::tok::space;
use rune::{El, Icon, Transition, icon, row, text};

use super::{CLEAR, CONTROL, Ringed};
use crate::theme::{Paint, radius, type_};

/// A square button with only a picture on it.
pub fn icon_button(p: Paint, key: &str, glyph: &'static Icon, label: &str, size: f32) -> El {
    row()
        .key(key)
        .size(size, size)
        .center()
        .radius(p.corner(radius::CONTROL).min(size / 4.0))
        .role("button")
        .label(label)
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .child(icon(glyph, 14.0).key("icon").color(p.t.text_secondary).group_color(p.t.text).a11y_hidden())
}

/// How much a button stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Quiet,
    Plain,
    Strong,
    Danger,
}

pub fn button(p: Paint, key: &str, label: &str, weight: Weight, enabled: bool) -> El {
    let p = if enabled { p } else { p.unringed() };
    let button = row()
        .key(key)
        .h(CONTROL)
        .px(if weight == Weight::Quiet { space::S2 } else { space::S3 })
        .center()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(label)
        .focusable(enabled)
        .ringed_at(if matches!(weight, Weight::Strong | Weight::Danger) { CLEAR } else { 0.0 }, p, key)
        .disabled(!enabled);
    let wash = (p.t.hover, p.t.press);
    let (button, ink, (hover, press)) = match weight {
        // In the color of what is said, not of what is told about it: a row says "In use" beside
        // "Remove", and only one of them can be pressed.
        Weight::Quiet => (p.quiet(button), p.t.text, wash),
        Weight::Plain => {
            (button.fill(p.raised).border(p.hair, p.t.card_border).shadow(1.0, 1.0, p.t.shadow_soft), p.t.text, wash)
        }
        Weight::Strong => (button.fill(p.accent), p.on_accent, p.shades(p.accent, p.on_accent)),
        Weight::Danger => (button.fill(p.danger_fill), p.on_danger, p.shades(p.danger_fill, p.on_danger)),
    };
    // It comes with its button. Fading in once more, it would be read late.
    let label = text(label).key("label").font(type_::LABEL).color(ink).transition(Transition::none()).a11y_hidden();
    let button = button.child(label);
    if enabled { button.hover(hover).press(press).press_scale(0.97) } else { button.dim(0.5) }
}

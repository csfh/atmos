//! Tooltips.

use std::time::Duration;

use rune::tok::{TextStyle, space};
use rune::{Align, El, Side, Vec2, row, text};

use super::Ui;
use super::shortcuts::keys_of;
use super::surfaces::pops;
use super::words::balanced;
use crate::state::AppState;
use crate::theme::type_;

/// Before a tooltip shows on something that can be told without it.
pub const TIP_DELAY: f32 = 0.4;

/// Has a tooltip say `what` on `side` of `e`, which has this key, once the pointer has rested on
/// it for `delay` seconds.
pub fn tipped(u: &Ui, e: El, key: &str, what: &str, (side, delay): (Side, f32)) -> El {
    if u.s.tips.on.as_deref() == Some(key) {
        tip(u, key, (what, type_::HINT), "", side);
    }
    pointed(u, e, key, delay)
}

/// `tipped`, for what also has a shortcut, written like "Alt + Left".
pub fn tipped_with(u: &Ui, e: El, key: &str, what: &str, shortcut: &str, (side, delay): (Side, f32)) -> El {
    if u.s.tips.on.as_deref() == Some(key) {
        tip(u, key, (what, type_::HINT), shortcut, side);
    }
    pointed(u, e.shortcut_hint(shortcut.replace(' ', "")), key, delay)
}

/// Has a tooltip say the whole of a text, `e`, while it is cut off. It gets `key`, which no other
/// text on the page may have, and `font` is what it is set in. What is read letter by letter is so in both.
pub fn told_whole(u: &Ui, e: El, key: &str, words: &str, font: TextStyle) -> El {
    told_beyond(u, e, key, (words, words), font)
}

/// [`told_whole`] for a text of which only `shown` is there, if that is less.
pub fn told_beyond(u: &Ui, e: El, key: &str, (words, shown): (&str, &str), font: TextStyle) -> El {
    if u.s.tips.on.as_deref() == Some(key) && (shown != words || cut_off(u, key, words, font)) {
        let font = if font == type_::CODE { font } else { type_::HINT };
        tip(u, key, (words, font), "", Side::Top);
    }
    pointed(u, e.key(key), key, TIP_DELAY)
}

/// Remembers that the pointer rests on `e`, once it has for `delay` seconds. What it only passes, as
/// a list scrolls under it, isn't told: each time would draw the whole page again. Whoever comes
/// from another tooltip is reading them, and doesn't wait again.
fn pointed(u: &Ui, e: El, key: &str, delay: f32) -> El {
    let key = key.to_string();
    // Not zero: Rune doesn't tell of the pointer leaving if there was no delay when it came, and is one now.
    let wait = Duration::from_secs_f32(if u.s.tips.left.is_some() { 0.001 } else { delay });
    e.hover_delays(wait, Duration::ZERO).on_hover_change(move |s: &mut AppState, inside, _| {
        if inside {
            s.tips.on = Some(key.clone());
            s.tips.shown.set(false);
        } else if s.tips.on.as_ref() == Some(&key) {
            s.tips.on = None;
            if s.tips.shown.take() {
                s.tips.left = Some((key.clone(), None));
            }
        }
    })
}

fn tip(u: &Ui, key: &str, what: (&str, TextStyle), shortcut: &str, side: Side) {
    if u.s.overlay.is_none() {
        u.s.tips.shown.set(true);
        show_tip(u, key, what, shortcut, side, 0.0, 6.0);
    }
}

/// How wide a tooltip can be.
const TIP: f32 = 280.0;

/// The most lines of a tooltip. What is longer, such as a variable with a whole program in it, would cover the page.
const TIP_LINES: usize = 12;

pub(super) fn show_tip(
    u: &Ui,
    key: &str,
    (what, font): (&str, TextStyle),
    shortcut: &str,
    side: Side,
    delay: f32,
    gap: f32,
) {
    let p = u.p;
    // It grows from what it is about.
    let (origin, slide) = match side {
        Side::Top => (Vec2::new(0.5, 1.0), space::S1),
        Side::Bottom => (Vec2::new(0.5, 0.0), -space::S1),
        Side::Left => (Vec2::new(1.0, 0.5), 0.0),
        Side::Right => (Vec2::new(0.0, 0.5), 0.0),
    };
    let caps = keys_of(shortcut).into_iter().filter(|key| !key.is_empty()).enumerate().map(|(i, key)| {
        let name = text(key).key("name").font(type_::CAPTION).color(p.t.bg);
        row().key(format!("cap-{i}")).h(16.0).min_w(16.0).px(space::S1).center().radius(p.corner(4.0)).child(name)
    });
    let caps = caps.map(|cap| cap.fill(p.t.bg.alpha(0.16)));
    // Beside keys it has less room, which only the layout knows.
    let around = 2.0 * space::S2;
    let widest = if shortcut.is_empty() { balanced(what, font, TIP - around) + around } else { TIP };
    let tip = row()
        .key("tip")
        .gap(space::S1)
        .center_y()
        .max_w(widest)
        .px(space::S2)
        .py(5.0)
        .radius(p.corner(6.0))
        .fill(p.t.text)
        .enter_delay(delay)
        // Whoever can't see it hears the name of what it is about.
        .a11y_hidden()
        .child(text(what).key("what").font(font).color(p.t.bg).wrap_anywhere().max_lines(TIP_LINES).shrink().min_w(0.0))
        .children(caps);
    u.layer.borrow_mut().push(pops(tip, origin, slide).anchored(key, side, Align::Center, gap));
}

/// How high a text is that wraps at `w`, also inside a word that is too long for a line.
pub(super) fn height(words: &str, font: TextStyle, w: f32) -> f32 {
    let breaks = rune::text::RichLayoutOptions::new().wrap_anywhere();
    rune::text::measure_with(words, &[], font, Some(w), breaks).1
}

pub(super) fn cut_off(u: &Ui, key: &str, words: &str, font: TextStyle) -> bool {
    let Some([w, h]) = u.cx.layout_size(key) else { return false };
    let one_line = h < 2.0 * font.size;
    rune::text::advance(words, font) > w + 0.5 && (one_line || height(words, font, w) > h + 1.0)
}

//! Buttons and switches.

use std::rc::Rc;

use rune::tok::{motion, space};
use rune::{El, Icon, Key, KeyEvent, Mods, Side, Transition, Tx, el, icon, row, text};

use super::tips::{TIP_DELAY, tipped, tipped_with};
use super::{CLEAR, CONTROL, Ringed, SWITCH, Ui};
use crate::hub::Hub;
use crate::state::{AppState, safe};
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;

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

/// What making a page a favorite is called, or no longer.
pub fn star_words(u: &Ui, hub: Hub) -> &'static str {
    if u.s.is_starred(hub) { "Remove from Favorites" } else { "Add to Favorites" }
}

/// The button that makes a page a favorite, or no longer. Among others it says which page, `of`. The one
/// for the open page has a shortcut.
pub fn star(u: &Ui, hub: Hub, key: &str, of: Option<&str>) -> El {
    let (p, on) = (u.p, u.s.is_starred(hub));
    let says = star_words(u, hub);
    let (glyph, color) = if on { (&icons::STAR_FILL, p.accent_text) } else { (&icons::FAVORITES, p.t.text_secondary) };
    let button = row()
        .key(key)
        .size(CONTROL, CONTROL)
        .center()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(of.map_or(says.into(), |of| format!("{says}: {of}")))
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.92)
        .pressed(move |s: &mut AppState| s.toggle_favorite(hub))
        .child(icon(glyph, 16.0).key("star").color(color).group_color(if on { p.accent_text } else { p.t.text }));
    let button = u.served(key, button);
    let how = (Side::Bottom, TIP_DELAY);
    match of {
        Some(_) => tipped(u, button, key, says, how),
        None => tipped_with(u, button, key, says, crate::pages::Shortcut::Favorite.keys(), how),
    }
}

/// How a control is pressed: by the pointer and Space, as Rune has it, and by Enter too. Rune only
/// lets Enter press the items of lists, menus and grids, which don't need this.
pub trait Pressed {
    fn pressed(self, f: impl Fn(&mut AppState) + 'static) -> El;
    fn pressed_tx(self, f: impl Fn(&mut AppState, &mut Tx) + 'static) -> El;
    /// Also says whether it was a key.
    fn pressed_by(self, f: impl Fn(&mut AppState, bool, &mut Tx) + 'static) -> El;
}

impl Pressed for El {
    fn pressed(self, f: impl Fn(&mut AppState) + 'static) -> El {
        self.pressed_tx(move |s, _| f(s))
    }

    fn pressed_tx(self, f: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
        let f = Rc::new(f);
        let by_enter = f.clone();
        self.on_press_tx(move |s: &mut AppState, tx: &mut Tx| f(s, tx)).on_key(
            move |s: &mut AppState, ev: &KeyEvent, tx| {
                let enter = ev.key == Key::Enter && ev.mods == Mods::default();
                // Held down, it presses once.
                if enter && !tx.key_repeat() && s.arrival.landed.is_none() {
                    by_enter(s, tx);
                }
                enter
            },
        )
    }

    fn pressed_by(self, f: impl Fn(&mut AppState, bool, &mut Tx) + 'static) -> El {
        let f = Rc::new(f);
        let by_key = f.clone();
        self.on_press_tx(move |s: &mut AppState, tx: &mut Tx| f(s, false, tx)).on_key(
            move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
                let presses = ev.key == Key::Enter || matches!(&ev.key, Key::Text(typed) if typed == " ");
                let presses = presses && ev.mods == Mods::default();
                if presses && !tx.key_repeat() && s.arrival.landed.is_none() {
                    by_key(s, true, tx);
                }
                presses
            },
        )
    }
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

/// What stands under a list that is too long to show at once.
pub enum Rest {
    /// The others show at a press. The keyboard goes on with the first of them, which has this key.
    More(String),
    /// They do, and can go again.
    Fewer,
}

/// The button under the first of a list that shows the others, or under all of them that leaves the
/// first. It says how many of `what` there are.
pub fn rest(p: Paint, list: &str, count: usize, what: &str, rest: Rest) -> El {
    let (more, place) = (safe(&format!("{list} more")), safe(&format!("{list} rest")));
    let (of, held) = (list.to_string(), place.clone());
    let what = if what.is_empty() { String::new() } else { format!(" {what}") };
    let button = match rest {
        Rest::More(next) => {
            let to = next.clone();
            let label = format!("Show all {count}{what}");
            button(p, &more, &label, Weight::Quiet, true).focus_return(next).pressed_by(move |s, by_key, tx| {
                s.long.shown.insert(of.clone(), usize::MAX);
                // At once, or the rows would be there before their card has the room.
                tx.instant();
                // Nothing moves from under a pointer.
                if by_key {
                    s.scroll.to = Some(to.clone());
                }
            })
        }
        Rest::Fewer => {
            let key = safe(&format!("{list} fewer"));
            let button = button(p, &key, &format!("Show fewer{what}"), Weight::Quiet, true);
            button.focus_return(more).pressed_by(move |s, _, tx| {
                s.long.shown.remove(&of);
                // At once, or what goes would fade out over what stays.
                tx.instant();
                // The list goes from above it.
                tx.keep_on_screen(held.clone());
            })
        }
    };
    row().key(place).w_full().justify_center().child(button)
}

/// The look of a switch. What holds it, `key`, is what is pressed, but the focus ring is here.
pub fn toggle_switch(p: Paint, key: &str, on: bool) -> El {
    let ((w, h), knob) = (SWITCH, 17.0);
    let inset = (h - knob) / 2.0;
    el().key("switch")
        .size(w, h)
        .radius(h / 2.0)
        .fill(if on { p.accent } else { p.t.control_off })
        .motion(motion::SNAPPY)
        // Also around one that is off, so that it doesn't jump as that is flipped.
        .ringed_at(CLEAR, p, key)
        .a11y_hidden()
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute(if on { w - knob - inset } else { inset }, inset)
                .radius(knob / 2.0)
                .fill(if on { p.knob_on } else { p.t.knob })
                .shadow(1.0, 2.0, p.t.knob_shadow),
        )
}

/// Makes `e` the thing that is pressed to flip something.
pub fn switchable(e: El, p: Paint, label: &str, on: bool, flip: impl Fn(&mut AppState) + 'static) -> El {
    e.role("switch").label(label).checked(on).focusable(true).hover(p.t.hover).press(p.t.press).pressed(flip)
}

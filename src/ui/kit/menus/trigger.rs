//! Buttons that open a menu.

use rune::{Color, El, Key, KeyEvent, Mods, Tx, row};

use crate::state::{AppState, Overlay};
use crate::theme::{Paint, laid, radius};
use crate::ui::kit::{Ringed, Ui};

/// What a button that opens a menu is filled with, over its own `fill`: as under the pointer for as long as the
/// menu is open, to show where it belongs. The layer around the menu keeps the pointer from it then.
pub fn trigger_fill(p: Paint, fill: Option<Color>, open: bool) -> Color {
    match fill {
        Some(fill) if open => laid(p.t.hover, fill),
        None if open => p.t.hover,
        fill => fill.unwrap_or(Color::TRANSPARENT),
    }
}

/// Whether a key opens the menu of the button that it is pressed on. Space does too, as it presses it.
pub(super) fn opens_menu(ev: &KeyEvent) -> bool {
    matches!(ev.key, Key::Enter | Key::Up | Key::Down) && ev.mods == Mods::default()
}

/// Has the arrows and Return open the menu of a button too, and not once more while they are held.
pub fn opened_by_keys(button: El, opens: impl Fn(&mut AppState) + 'static) -> El {
    button.on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
        let does = opens_menu(ev);
        if does && !tx.key_repeat() {
            opens(s);
        }
        does
    })
}

/// A button without a border whose menu, called `menu`, does things or leads to pages.
pub fn menu_trigger(u: &Ui, key: &'static str, menu: &'static str) -> El {
    let (p, open) = (u.p, u.s.shows_menu(menu));
    let opens = move |s: &mut AppState| s.overlay = Some(Overlay::Menu(menu.into()));
    let button = row()
        .key(key)
        .role("button")
        .expanded(open)
        .focusable(true)
        .ringed(p, key)
        .radius(p.corner(radius::CONTROL))
        .fill(trigger_fill(p, None, open))
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press(opens);
    opened_by_keys(button, opens)
}

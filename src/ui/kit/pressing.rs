//! Pressing a control.

use std::rc::Rc;

use rune::{El, Key, KeyEvent, Mods, Tx};

use crate::state::AppState;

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
        let pressed = self.on_press_tx(move |s: &mut AppState, tx: &mut Tx| f(s, tx));
        pressed_by_key(pressed, |key| *key == Key::Enter, move |s, tx| by_enter(s, tx))
    }

    fn pressed_by(self, f: impl Fn(&mut AppState, bool, &mut Tx) + 'static) -> El {
        let f = Rc::new(f);
        let by_key = f.clone();
        let pressed = self.on_press_tx(move |s: &mut AppState, tx: &mut Tx| f(s, false, tx));
        let presses = |key: &Key| *key == Key::Enter || matches!(key, Key::Text(typed) if typed == " ");
        pressed_by_key(pressed, presses, move |s, tx| by_key(s, true, tx))
    }
}

/// Held down, a key presses once.
fn pressed_by_key(el: El, presses: fn(&Key) -> bool, f: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
    el.on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
        let presses = presses(&ev.key) && ev.mods == Mods::default();
        if presses && !tx.key_repeat() && s.arrival.landed.is_none() {
            f(s, tx);
        }
        presses
    })
}

//! Which of the window's shortcuts a key is for. What is told of them is what they go by.

use atmos_protocol::Shortcut;
use rune::{Key, KeyEvent};

/// The one that these keys are for. With Ctrl, Shift and Z both Undo and Redo fit, and it is the one that takes
/// the most of them.
pub fn pressed(ev: &KeyEvent) -> Option<Shortcut> {
    let fitting = Shortcut::ALL.iter().filter(|shortcut| fits(shortcut.keys(), ev));
    fitting.max_by_key(|shortcut| parts(shortcut.keys()).count()).copied()
}

fn parts(keys: &str) -> impl Iterator<Item = &str> {
    keys.split(" + ")
}

/// Whether all of these keys are down. More may be: "/" takes Shift on many keyboards.
fn fits(keys: &str, pressed: &KeyEvent) -> bool {
    let (key, mods) = (&pressed.key, pressed.mods);
    parts(keys).all(|part| match part {
        "Ctrl" => mods.ctrl || mods.cmd || matches!(key, Key::Command(_)),
        "Shift" => mods.shift,
        "Alt" => mods.alt,
        "Enter" => *key == Key::Enter,
        "Left" => *key == Key::Left,
        "Right" => *key == Key::Right,
        sign => match key {
            // With Ctrl it is a command. Without, it is all that is pressed.
            Key::Text(typed) => typed == keys,
            Key::Command(typed) => sign != keys && typed.to_uppercase().eq(sign.chars()),
            _ => false,
        },
    })
}

#[cfg(test)]
mod tests {
    use Shortcut::*;
    use rune::Mods;

    use super::*;

    #[test]
    fn a_shortcut_is_what_is_told_of_it() {
        let held = |ctrl, shift, alt| Mods { ctrl, cmd: ctrl, shift, alt, ..Mods::default() };
        let all = [
            (Key::Text("/".into()), held(false, false, false), Search),
            (Key::Command('f'), held(true, false, false), SearchList),
            (Key::Command('j'), held(true, false, false), NextPage),
            (Key::Command('k'), held(true, false, false), PreviousPage),
            (Key::Left, held(false, false, true), Back),
            (Key::Right, held(false, false, true), Forward),
            (Key::Command('b'), held(true, false, false), Sidebar),
            (Key::Command('d'), held(true, false, false), Favorite),
            (Key::Command('/'), held(true, false, false), Shortcuts),
            (Key::Enter, held(true, false, false), Keep),
            (Key::Command('z'), held(true, false, false), Undo),
            (Key::Command('z'), held(true, true, false), Redo),
        ];
        assert_eq!(all.each_ref().map(|(.., shortcut)| *shortcut), Shortcut::ALL);
        for (key, mods, want) in all {
            assert_eq!(pressed(&KeyEvent { key: key.clone(), mods }), Some(want), "{key:?}");
            // With Shift as well, as on a Danish keyboard, where "/" is on the 7, and with all else.
            for more in [Mods { shift: true, ..mods }, held(true, true, true)] {
                let held = KeyEvent { key: key.clone(), mods: more };
                assert_eq!(pressed(&held), Some(if want == Undo { Redo } else { want }), "{held:?}");
                // Two that fit the same keys have to be meant to, or one takes them from the other.
                let fitting = Shortcut::ALL.iter().copied();
                let fitting: Vec<_> = fitting.filter(|shortcut| fits(shortcut.keys(), &held)).collect();
                assert!(fitting == [want] || fitting == [Undo, Redo], "{held:?}: {fitting:?}");
            }
        }
        let typed = KeyEvent { key: Key::Text("/".into()), mods: held(true, false, false) };
        assert_eq!(pressed(&typed), Some(Search));
        for (key, mods) in [
            (Key::Text("f".into()), held(false, false, false)),
            (Key::Text("F".into()), held(true, true, false)),
            (Key::Command('q'), held(true, false, false)),
            (Key::Enter, held(false, true, false)),
            (Key::Left, held(true, false, false)),
        ] {
            assert_eq!(pressed(&KeyEvent { key: key.clone(), mods }), None, "{key:?}");
        }
    }
}

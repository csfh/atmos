//! The shortcuts that work anywhere in the window. What is told of them is what they go by.

use rune::{Key, KeyEvent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shortcut {
    Search,
    SearchList,
    NextPage,
    PreviousPage,
    Back,
    Forward,
    Sidebar,
    Favorite,
    Shortcuts,
    Keep,
    Undo,
    Redo,
}

use Shortcut::*;

/// Each with its keys and what it does, in the order in which they are listed.
pub const SHORTCUTS: [(Shortcut, &str, &str); 12] = [
    (Search, "/", "Search settings"),
    (SearchList, "Ctrl + F", "Search the list on the page"),
    (NextPage, "Ctrl + J", "Next page"),
    (PreviousPage, "Ctrl + K", "Previous page"),
    (Back, "Alt + Left", "Back"),
    (Forward, "Alt + Right", "Forward"),
    (Sidebar, "Ctrl + B", "Collapse or expand the sidebar"),
    (Favorite, "Ctrl + D", "Add or remove a favorite page"),
    (Shortcuts, "Ctrl + /", "Show keyboard shortcuts"),
    (Keep, "Ctrl + Enter", "Keep a change that needs confirming"),
    (Undo, "Ctrl + Z", "Undo the last change"),
    (Redo, "Ctrl + Shift + Z", "Redo the last change"),
];

impl Shortcut {
    /// Its keys, as they are told: "Alt + Left".
    pub fn keys(self) -> &'static str {
        SHORTCUTS.iter().find(|(shortcut, ..)| *shortcut == self).map_or("", |(_, keys, _)| keys)
    }

    /// The one that has these keys.
    pub fn of(pressed: &KeyEvent) -> Option<Shortcut> {
        let keys = written(pressed)?;
        SHORTCUTS.iter().find(|(_, of, _)| *of == keys).map(|(shortcut, ..)| *shortcut)
    }
}

/// Keys that were pressed, as the list has them.
fn written(pressed: &KeyEvent) -> Option<String> {
    let mods = pressed.mods;
    Some(match &pressed.key {
        Key::Text(sign) => sign.clone(),
        // A sign may take Shift to be typed at all, as "/" does on many keyboards.
        Key::Command(letter) if mods.shift && letter.is_alphabetic() => {
            format!("Ctrl + Shift + {}", letter.to_uppercase())
        }
        Key::Command(sign) => format!("Ctrl + {}", sign.to_uppercase()),
        Key::Enter if mods.ctrl || mods.cmd => "Ctrl + Enter".into(),
        Key::Left if mods.alt => "Alt + Left".into(),
        Key::Right if mods.alt => "Alt + Right".into(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    #[test]
    fn a_shortcut_is_what_is_told_of_it() {
        let held = |ctrl, shift, alt| Mods { ctrl, cmd: ctrl, shift, alt, ..Mods::default() };
        for (key, mods, want) in [
            (Key::Text("/".into()), held(false, false, false), Some(Search)),
            // "/" is on the 7 of a Danish keyboard.
            (Key::Text("/".into()), held(false, true, false), Some(Search)),
            (Key::Command('/'), held(true, true, false), Some(Shortcuts)),
            (Key::Command('z'), held(true, false, false), Some(Undo)),
            (Key::Command('z'), held(true, true, false), Some(Redo)),
            (Key::Command('q'), held(true, false, false), None),
            (Key::Left, held(false, false, true), Some(Back)),
            (Key::Left, held(false, false, false), None),
            (Key::Enter, held(true, false, false), Some(Keep)),
            (Key::Enter, held(false, false, false), None),
        ] {
            assert_eq!(Shortcut::of(&KeyEvent { key: key.clone(), mods }), want, "{key:?}");
        }
        // Each is there once, and so are its keys.
        for (n, (shortcut, keys, _)) in SHORTCUTS.iter().enumerate() {
            assert_eq!(shortcut.keys(), *keys);
            assert!(SHORTCUTS[..n].iter().all(|(_, other, _)| other != keys), "{keys}");
        }
    }
}

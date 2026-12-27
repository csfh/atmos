//! Going to an option by typing how it begins.

use std::rc::Rc;
use std::time::{Duration, Instant};

use atmos_protocol::view::Offered;
use rune::{Key, KeyEvent, Tx};

use super::option::option_key;
use crate::state::AppState;

/// The letter that a key types, if it isn't part of a shortcut.
pub(super) fn letter(ev: &KeyEvent) -> Option<&str> {
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo);
    match &ev.key {
        Key::Text(typed) if plain && !typed.trim().is_empty() => Some(typed),
        _ => None,
    }
}

/// The name of each option in small letters, and its value.
pub(super) fn named_values(options: &[Offered]) -> Rc<[(String, String)]> {
    options.iter().map(|o| (o.label.to_lowercase(), o.value.clone())).collect()
}

/// The first option that begins with what was typed, or else has a word that does: few would look for a browser
/// under its maker. A single letter leads on `from` an option to the next one.
pub(super) fn begins(names: &[(String, String)], typed: &str, from: Option<usize>) -> Option<String> {
    let typed = typed.to_lowercase();
    let skip = from.filter(|_| typed.chars().count() == 1).map_or(0, |i| i + 1);
    let mut order = names.iter().skip(skip).chain(names.iter().take(skip));
    let has_word = |name: &str| name.match_indices(&typed).any(|(i, _)| !name[..i].ends_with(char::is_alphanumeric));
    let first = order.clone().find(|(name, _)| name.starts_with(&typed));
    first.or_else(|| order.find(|(name, _)| has_word(name))).map(|(_, value)| value.clone())
}

/// Takes the highlight to the option that begins with what is typed. Says whether the key was a letter.
pub(super) fn spell(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx, names: &[(String, String)]) -> bool {
    /// Letters that follow each other this fast are one word.
    const PAUSE: Duration = Duration::from_secs(1);
    let typed = s.menu.word.as_ref().filter(|(_, at)| at.is_some_and(|at| at.elapsed() < PAUSE));
    let typed = typed.map_or(String::new(), |(typed, _)| typed.clone());
    // In the middle of a name a space is a part of it, and chooses nothing.
    let space = matches!(&ev.key, Key::Text(key) if key == " ") && !typed.is_empty();
    let Some(more) = letter(ev).or(space.then_some(" ")) else {
        if let Some((_, at)) = &mut s.menu.word {
            *at = None;
        }
        // Enter and Space choose it, and Escape closes the menu.
        let moves = match &ev.key {
            Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => true,
            Key::Text(typed) => !typed.trim().is_empty(),
            _ => false,
        };
        if moves {
            s.menu.pointed = None;
            tx.instant();
        }
        return false;
    };
    let whole = format!("{typed}{more}");
    // The same one again leads on to the next option.
    let again = !space && typed.to_lowercase().ends_with(&more.to_lowercase()) && begins(names, &whole, None).is_none();
    let on = tx.focused().map(ToString::to_string);
    let on = |value: &str| match &s.menu.pointed {
        Some(pointed) => pointed == value,
        None => on.as_ref().is_some_and(|key| *key == option_key(value)),
    };
    let now = names.iter().position(|(_, value)| on(value));
    match begins(names, if again { more } else { &whole }, now) {
        Some(to) => {
            s.menu.pointed = Some(to);
            s.menu.word = Some((whole, Some(Instant::now())));
            tx.instant();
        }
        // What was typed until then still counts.
        None if !typed.is_empty() => s.menu.word = Some((typed, Some(Instant::now()))),
        None => {}
    }
    true
}

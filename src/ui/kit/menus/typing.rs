//! Going to an option by typing how it begins.

use std::rc::Rc;

use rune::{Key, KeyEvent};

use crate::metrics::Offered;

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

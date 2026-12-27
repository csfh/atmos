//! Sentences and names in plain text, for whatever shows them.

use crate::paths::UNIT;

/// What atmosd says went wrong, as a sentence of its own. It writes its reasons to follow a colon.
pub fn sentence(reason: &str) -> String {
    let said = capital(reason.trim_end());
    if said.is_empty() || said.ends_with(['.', '!', '?', '…', ':']) { said } else { said + "." }
}

/// With a capital to begin a sentence with, but for the name of a program or a file.
pub fn capital(words: &str) -> String {
    let first = words.split(' ').next().unwrap_or_default();
    let is_word = first != UNIT && first.chars().all(|c| c.is_alphabetic() || c == '\'');
    if is_word { raised(words) } else { words.to_string() }
}

/// With its first letter as a capital, whatever it is of.
pub fn raised(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// A label within a sentence: "Copy kernel version", but "Copy IP address" and "Copy Omarchy version".
pub fn mid_sentence(label: &str) -> String {
    const NAMES: [&str; 9] = ["Atmos", "Bluetooth", "Caps", "Docker", "Git", "Hyprland", "Linux", "Num", "Omarchy"];
    if ["Do Not Disturb", "Secure Boot"].iter().any(|name| label.starts_with(name)) {
        return label.to_string();
    }
    let first = label.split(' ').next().unwrap_or_default();
    let mut letters = label.chars();
    match letters.next() {
        Some(c) if !NAMES.contains(&first) && !first.chars().skip(1).any(char::is_uppercase) => {
            c.to_lowercase().chain(letters).collect()
        }
        _ => label.to_string(),
    }
}

/// What to do about an empty field: "Enter a name", but "Enter the keys".
pub fn missing(label: &str) -> String {
    let many = label.ends_with('s') && !label.ends_with("ss");
    let article = if many || label == "Text" { "the" } else { "a" };
    format!("Enter {article} {}", mid_sentence(label))
}

/// What a search says that found nothing.
pub fn no_match(query: &str) -> String {
    format!("Nothing matches “{}”", query.trim())
}

/// What a search for keys says that found none.
pub fn unused(keys: &str) -> String {
    format!("No desktop shortcut uses {keys}")
}

/// Where something is among others now that it was moved, for who only hears it.
pub fn moved_to(name: &str, place: usize, count: usize) -> String {
    format!("{name}, {place} of {count}")
}

/// A text in which `backticks` set commands apart, for where there is only one kind of letters. One backtick that has
/// no other half is meant to be there.
pub fn bare(words: &str) -> String {
    if words.matches('`').count().is_multiple_of(2) { words.replace('`', "") } else { words.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_abbreviations_keep_their_capitals_in_a_sentence() {
        for (label, within) in [
            ("Kernel version", "kernel version"),
            ("IP address", "IP address"),
            ("DNS servers", "DNS servers"),
            ("SSH sign-in command", "SSH sign-in command"),
            ("Wi-Fi", "Wi-Fi"),
            ("Omarchy version", "Omarchy version"),
            ("Caps Lock key", "Caps Lock key"),
            ("Turn on Num Lock at startup", "turn on Num Lock at startup"),
            ("Git name", "Git name"),
            ("Docker without a password", "Docker without a password"),
            ("Secure Boot", "Secure Boot"),
            ("Security key", "security key"),
            ("Do Not Disturb", "Do Not Disturb"),
            ("", ""),
        ] {
            assert_eq!(mid_sentence(label), within);
        }
    }

    #[test]
    fn an_empty_field_is_asked_for_as_people_would() {
        for (label, says) in [
            ("Name", "Enter a name"),
            ("Keys", "Enter the keys"),
            ("Minutes", "Enter the minutes"),
            ("Text", "Enter the text"),
            ("Git address", "Enter a Git address"),
        ] {
            assert_eq!(missing(label), says);
        }
    }
}

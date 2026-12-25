//! The words of a query, and which of them say what is looked for.

use super::index::{PLACES, plain};

/// A query without what everything here is: "theme settings" are those of the theme.
pub(super) fn subject(query: &str) -> &str {
    const KINDS: [&str; 5] = ["settings", "setting", "options", "preferences", "configuration"];
    match query.trim_end().rsplit_once(' ') {
        Some((rest, last)) if !rest.trim().is_empty() && KINDS.contains(&last.to_lowercase().as_str()) => rest,
        _ => query,
    }
}

/// "Wi-fi" is one word, or it would find whatever has a "wi" and a "fi". "Sound/volume" is two.
pub(super) fn whole(query: &str) -> Vec<String> {
    query.split_whitespace().map(|word| plain(word).concat()).filter(|word| !word.is_empty()).collect()
}

/// A query without the words that say that somebody wants to change something, or all of it if it is only those.
pub fn without_asides(query: &str) -> String {
    let about: Vec<&str> = query.split_whitespace().filter(|word| !is_aside(&word.to_lowercase())).collect();
    if about.is_empty() { query.to_string() } else { about.join(" ") }
}

pub(super) fn is_aside(word: &str) -> bool {
    ASKING.contains(&word) || ASIDE.contains(&word)
}

/// What makes a question of what is looked for.
pub(super) const ASKING: &[&str] = &[
    "a", "am", "an", "are", "can", "computer", "did", "do", "does", "gets", "getting", "have", "how", "i", "is", "it",
    "laptop", "many", "much", "my", "pc", "so", "the", "to", "what", "where", "which", "who", "why",
];

/// What says that somebody wants to do something, not what it is about.
const ASIDE: &[&str] = &[
    "add",
    "adjust",
    "and",
    "change",
    "check",
    "choose",
    "config",
    "configuration",
    "configure",
    "disable",
    "edit",
    "enable",
    "for",
    "from",
    "get",
    "make",
    "manager",
    "not",
    "off",
    "now",
    "open",
    "options",
    "preferences",
    "select",
    "set",
    "setting",
    "settings",
    "too",
    "turn",
    "use",
    "with",
    "working",
];

/// "Wi fi" as one word too. Longer parts say enough by themselves, but these begin a lot of words. Only
/// where that makes the beginning of what something is called.
pub(super) fn joined(words: &[String]) -> Vec<String> {
    let short = |word: &str| word.chars().count() <= 3;
    let known = |start: &str| PLACES.iter().any(|p| p.label.iter().chain(&p.also).any(|word| word.starts_with(start)));
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for word in words {
        match out.last_mut().filter(|last| open && short(last) && short(word) && known(&format!("{last}{word}"))) {
            Some(last) => {
                last.push_str(word);
                open = false;
            }
            None => {
                out.push(word.clone());
                open = true;
            }
        }
    }
    out
}

/// The words of a query that can say why something was found. In "how do I change my wallpaper" the first three
/// only ask, and "do" is in "dock" too. With nothing else, they are what is looked for.
pub fn telling(query: &str) -> String {
    let tells = |word: &&str| !word.is_empty() && !ASKING.contains(&word.to_lowercase().as_str());
    let words: Vec<&str> = query.split_whitespace().map(|word| word.trim_end_matches('?')).filter(tells).collect();
    if words.is_empty() { query.to_string() } else { words.join(" ") }
}

//! Sentences, and commands and matches in them.

use rune::{El, el, text};

use crate::paths::UNIT;
use crate::theme::{Paint, type_};

/// Keeps the last two words of a sentence together, so that where it wraps, no word is left alone on
/// the last line. Long ones may part, as in a path, or a narrow line would break inside them. Of
/// three words, the first would be left alone instead, so that is only for a last one that is shorter.
pub fn together(words: &str) -> String {
    const LONG: usize = 14;
    match words.rsplit_once(' ') {
        Some((rest, last)) if last.chars().count() <= LONG => {
            let before = rest.rsplit(' ').next().unwrap_or(rest);
            let first = rest.split(' ').next().unwrap_or(rest);
            let apart = match rest.split(' ').count() {
                1 => true,
                2 => last.chars().count() >= first.chars().count(),
                _ => false,
            };
            if apart || before.chars().count() > LONG { words.to_string() } else { format!("{rest}\u{a0}{last}") }
        }
        _ => words.to_string(),
    }
}

/// A text in which `backticks` set a command or a path apart. Both stay on one line if they fit there,
/// so this is not for what can be selected: there are other spaces in it, and joints that nobody sees.
pub fn prose(p: Paint, words: &str) -> El {
    let words = &*together(words);
    let parts: Vec<&str> = words.split('`').collect();
    // One without its other half is a backtick.
    if parts.len() < 3 || parts.len().is_multiple_of(2) {
        return text(words);
    }
    // The fill of code goes a little past its letters. This is as wide, and no line ends at it.
    const ROOM: char = '\u{202f}';
    // Where a path could part.
    const JOINED: &str = "/\u{2060}";
    let (mut said, mut spans) = (String::new(), Vec::new());
    for (i, part) in parts.into_iter().enumerate() {
        if i.is_multiple_of(2) {
            said.push_str(part);
        } else {
            said.push(ROOM);
            let from = said.len();
            said.push_str(&part.replace(' ', "\u{a0}").replace('/', JOINED));
            let code = rune::Span::new(from, said.len()).mono().size(type_::CAPTION.size).color(p.t.text);
            spans.push(code.bg(p.t.control_track, 2.0));
            said.push(ROOM);
        }
    }
    // It is read out as it was written.
    text(said).spans(spans).a11y_value(bare(words))
}

/// [`prose`] for what can be selected, such as why something failed. Only the letters set a command
/// apart, and what is copied has no other characters in it.
pub fn prose_to_copy(words: &str) -> El {
    let parts: Vec<&str> = words.split('`').collect();
    if parts.len() < 3 || parts.len().is_multiple_of(2) {
        return text(words);
    }
    let (mut from, mut spans) = (0, Vec::new());
    for (i, part) in parts.iter().enumerate() {
        if !i.is_multiple_of(2) {
            spans.push(rune::Span::new(from, from + part.len()).mono().size(type_::CAPTION.size));
        }
        from += part.len();
    }
    text(bare(words)).spans(spans)
}

/// What [`prose`] is given, for where there is only one kind of letters. One backtick that has no other
/// half is meant to be there.
pub fn bare(words: &str) -> String {
    if words.matches('`').count().is_multiple_of(2) { words.replace('`', "") } else { words.into() }
}

/// What atmosd says went wrong, as a sentence of its own. It writes its reasons to follow a colon.
pub fn sentence(reason: &str) -> String {
    let said = capital(reason.trim_end());
    if said.is_empty() || said.ends_with(['.', '!', '?', '…', ':']) { said } else { said + "." }
}

/// Has `e`, which says `words`, on one line that is cut off where there is no room. A single name,
/// such as of a package or a file, is cut in its middle: many begin alike, and differ in how they end.
pub fn one_line(e: El, words: &str) -> El {
    if words.contains(char::is_whitespace) { e.truncate() } else { e.truncate_middle() }
}

/// With a capital to begin with.
pub fn capital(reason: &str) -> String {
    let first = reason.split(' ').next().unwrap_or_default();
    let mut rest = reason.chars();
    match rest.next() {
        // Not the name of a program or a file.
        Some(_) if first == UNIT => reason.to_string(),
        Some(c) if first.chars().all(|c| c.is_alphabetic() || c == '\'') => c.to_uppercase().chain(rest).collect(),
        _ => reason.to_string(),
    }
}

/// A text in the results of a search, with what was typed standing out. A color leaves the text as
/// wide as it was, unlike bold letters. `least` is how many letters mean something in the middle of
/// a word.
pub fn marked(p: Paint, words: &str, query: &str, least: usize) -> El {
    let marks = crate::pages::marks(words, query, least).into_iter();
    text(words).spans(marks.map(|(from, to)| rune::Span::new(from, to).color(p.accent_text)).collect::<Vec<_>>())
}

/// Told to whoever listens, as it changes, and not seen. Nothing is told while it is empty.
pub fn heard(words: String) -> El {
    el().key("said").absolute(0.0, 0.0).size(1.0, 1.0).role("status").label(words)
}

/// What a search says that found nothing.
pub fn no_match(query: &str) -> String {
    format!("Nothing matches “{}”", query.trim())
}

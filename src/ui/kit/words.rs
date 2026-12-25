//! Sentences, and commands and matches in them.

use rune::text::RichLayoutOptions;
use rune::tok::TextStyle;
use rune::{El, el, text};

use crate::paths::UNIT;
use crate::theme::{Paint, type_};

/// Keeps the last two words of a sentence together, so that where it wraps, no word is left alone on
/// the last line. Long ones may part, as in a path, or a narrow line would break inside them. Of
/// three words, the first would be left alone instead, so that is only for a last one that is shorter.
/// A longer text keeps a few more: "for a minute." is little for a line, too.
pub fn together(words: &str) -> String {
    match last_two(words) {
        Some((rest, end)) => more_together(rest, end),
        None => words.to_string(),
    }
}

/// The last two words as one, and what is before them, if they are to stay together.
fn last_two(words: &str) -> Option<(&str, String)> {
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
            let long = before.chars().count() > LONG;
            (!apart && !long).then(|| (&rest[..rest.len() - before.len()], format!("{before}\u{a0}{last}")))
        }
        _ => None,
    }
}

/// [`prose`] in a column this narrow, beside a control. Its lines are about equally long, which leaves no word
/// alone by itself. Kept together, the last few would leave one alone on the line before them.
pub fn prose_within(p: Paint, words: &str, room: f32) -> El {
    // Letters of code are as wide as they are, which isn't known here.
    if words.contains('`') {
        return prose(p, words);
    }
    let said = last_two(words).map_or_else(|| words.to_string(), |(rest, end)| rest.to_string() + &end);
    let most = balanced(&said, type_::HINT, room);
    text(said).max_w(most)
}

/// How wide a text may be so that its lines are about equally long, and no more of them than at `most`. This is
/// for what stands by itself, in the middle or in a tooltip, where a short last line looks like a mistake.
pub fn balanced(words: &str, style: TextStyle, most: f32) -> f32 {
    /// Nobody sees it in more lines than this, and it takes longer to find.
    const LINES: f32 = 6.0;
    /// For the letters of another zoom, which may be a little wider.
    const SPARE: f32 = 2.0;
    let anywhere = RichLayoutOptions::new().wrap_anywhere();
    let high = |width: f32| rune::text::measure_with(words, &[], style, Some(width), anywhere).1;
    let (one, all) = (high(f32::MAX), high(most));
    if all <= one || all > one * LINES {
        return most;
    }
    // Narrower than its longest word, that would part.
    let word = rune::text::measure(words, &[], style, Some(0.0)).0.min(most);
    if high(word) <= all {
        return (word + SPARE).min(most);
    }
    let (mut less, mut enough) = (word, most);
    while enough - less > 2.0 {
        let half = f32::midpoint(less, enough);
        if high(half) > all { less = half } else { enough = half }
    }
    (enough + SPARE).min(most)
}

/// Joins to the end of a text the words of its sentence before it, until that is enough for a line. It is
/// never more than fits beside a control in the narrowest window, and leaves no single word of them.
fn more_together(rest: &str, mut end: String) -> String {
    const TEXT: usize = 40;
    const ENOUGH: usize = 14;
    const MOST: usize = 20;
    if rest.chars().count() + end.chars().count() < TEXT {
        return rest.to_string() + &end;
    }
    let sentence = rest.rfind(". ").map_or(0, |at| at + 2);
    if rest[sentence..].chars().count() + end.chars().count() <= MOST {
        return rest[..sentence].to_string() + &rest[sentence..].replace(' ', "\u{a0}") + &end;
    }
    let mut from = rest.len();
    while end.chars().count() < ENOUGH {
        let before = rest[sentence..from].trim_end();
        let (others, word) = before.rsplit_once(' ').unwrap_or(("", before));
        let long = word.chars().count() + 1 + end.chars().count() > MOST;
        if word.is_empty() || long || !others.is_empty() && !others.contains(' ') {
            break;
        }
        from = sentence + before.len() - word.len();
        end = format!("{word}\u{a0}{end}");
    }
    rest[..from].to_string() + &end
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

/// A text in the results of a search, with what was typed standing out. A color leaves the text as
/// wide as it was, unlike bold letters. `least` is how many letters mean something in the middle of
/// a word.
pub fn marked(p: Paint, words: &str, query: &str, least: usize) -> El {
    let marks = crate::pages::marks(words, query, least).into_iter();
    text(words).spans(marks.map(|(from, to)| rune::Span::new(from, to).color(p.accent_text)).collect::<Vec<_>>())
}

/// Where in `1.14.0 → 1.15.1` the new version is no longer as the old one: at its `15.1`. Numbers are
/// compared as a whole. None if this isn't two versions, or nothing is new.
pub fn news(versions: &str) -> Option<usize> {
    let (was, now) = versions.split_once(" → ")?;
    let same: usize = was.chars().zip(now.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let ends = |rest: &str| !rest.starts_with(char::is_alphanumeric);
    let from = if ends(&was[same..]) && ends(&now[same..]) {
        same + now[same..].find(char::is_alphanumeric)?
    } else {
        now[..same].rfind(|c: char| !c.is_alphanumeric()).map_or(0, |at| at + 1)
    };
    Some(versions.len() - now.len() + from)
}

/// Told to whoever listens, as it changes, and not seen. Nothing is told while it is empty.
pub fn heard(words: String) -> El {
    el().key("said").absolute(0.0, 0.0).size(1.0, 1.0).role("status").label(words)
}

/// What a search says that found nothing.
pub fn no_match(query: &str) -> String {
    format!("Nothing matches “{}”", query.trim())
}

/// What a search for keys says that found none.
pub fn unused(keys: &str) -> String {
    format!("No desktop shortcut uses {keys}")
}

#[cfg(test)]
mod tests {
    use super::super::NAME;
    use super::super::tips::height;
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

    #[test]
    fn what_is_new_about_a_version_is_known() {
        for (versions, new) in [
            ("3.35.11 → 3.36.4", "36.4"),
            ("7.3.10-4 → 7.3.10-6", "6"),
            ("1.1.4 → 1.1.8", "8"),
            ("1.9 → 1.10", "10"),
            ("1.1 → 1.10", "10"),
            ("1.1 → 1.1.2", "2"),
            ("5.0-1 → 1:5.0-1", "1:5.0-1"),
            ("2026.12.14 → 2027.01.02", "2027.01.02"),
            ("r12.ab3f → r13.c01d", "r13.c01d"),
            ("1.0+é1 → 1.0+é2", "é2"),
        ] {
            assert_eq!(news(versions).map(|from| &versions[from..]), Some(new), "{versions}");
        }
        for same in ["3.35.11", "", "1.1 → 1.1", "1.1.2 → 1.1", "No updates"] {
            assert_eq!(news(same), None, "{same}");
        }
    }
    use crate::hub::Hub;
    use crate::pages::{self, Item};

    /// The lines of what stands alone are about as long as each other, no more than they were, and no word parts.
    #[test]
    fn lines_are_balanced() {
        let two = "Right-click a page in the sidebar, or press the star at its top, to add it here and on Home.";
        for (words, most) in [(two, 270.0), (two, 340.0), ("No page or setting matches this. Try another word.", 180.0)]
        {
            let wide = balanced(words, type_::BODY, most);
            assert!(wide < most, "{wide} of {most}: {words}");
            assert_eq!(height(words, type_::BODY, wide), height(words, type_::BODY, most), "{words}");
            assert!(height(words, type_::BODY, wide - 6.0) > height(words, type_::BODY, most), "{words}");
        }
        // One line stays one, and a long word whole.
        assert_eq!(balanced("Mute", type_::HINT, 264.0), 264.0);
        let word = rune::text::advance("A_VARIABLE_WITH_A_LONG_NAME", type_::HINT);
        assert!(balanced("Sets A_VARIABLE_WITH_A_LONG_NAME now", type_::HINT, word + 10.0) >= word);
    }

    #[test]
    fn the_last_line_has_some_words() {
        for (words, end) in [
            ("Other formats keep the original PNG for a minute.", "PNG for a minute."),
            ("Content moves in the same direction as your fingers, like on a phone.", "like on a phone."),
            // The sentence goes on from line to line, but not with a single word.
            ("Looks up website addresses. Asks for your password.", "your password."),
            // All of a short one, and none of the one before it.
            ("Drag to select an area, or click a window. It also has sound.", "It also has sound."),
            ("Drag to select an area, or click a window. Includes sound.", "Includes sound."),
            // Short ones are as they were.
            ("Notify me about crashes", "about crashes"),
            ("Pointer speed", "speed"),
        ] {
            let said = together(words);
            assert_eq!(said.replace('\u{a0}', " "), words);
            assert_eq!(said.rsplit(' ').next().unwrap().replace('\u{a0}', " "), end, "{words}");
        }
    }

    /// Nothing gets higher by it, however narrow it is.
    #[test]
    fn what_is_kept_together_takes_no_more_lines() {
        let hints = Hub::ALL.iter().flat_map(|&hub| pages::of(hub)).flat_map(|section| section.items);
        let hints = hints.filter_map(|item| match item {
            Item::Set(_, _, hint) | Item::With(_, _, hint, _) => Some(*hint),
            Item::Run(run) => Some(run.hint),
            Item::Note(note) => Some(*note),
            _ => None,
        });
        let hints: Vec<_> = hints.map(|hint| (hint, 120)).collect();
        assert!(hints.len() > 100);
        // What stands below the title of a page has all of its width.
        let all = hints.into_iter().chain(Hub::ALL.iter().map(|hub| (hub.description(), 300)));
        for (words, narrowest) in all {
            for w in (narrowest..480).step_by(6) {
                let high = |words: &str| height(words, type_::HINT, w as f32);
                assert!(high(&together(words)) <= high(words), "{w}: {words}");
            }
        }
    }

    /// What is kept together in a hint fits beside a control in the narrowest window, or it would part anywhere,
    /// such as within a number.
    #[test]
    fn what_is_kept_together_fits_beside_a_control() {
        let hints = Hub::ALL.iter().flat_map(|&hub| pages::of(hub)).flat_map(|section| section.items);
        for item in hints {
            let Item::Set(_, _, hint) = item else { continue };
            let piece = |words: &str| rune::text::measure(words, &[], type_::HINT, Some(0.0)).0;
            let widest = hint.split(' ').map(piece).fold(0.0, f32::max);
            assert!(widest <= NAME, "{widest}: {hint}");
        }
    }
}

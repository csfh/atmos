//! Sentences, and commands and matches in them.

use rune::text::RichLayoutOptions;
use rune::tok::TextStyle;
use rune::{El, el, text};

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

/// A text in which `backticks` set commands apart, for where there is only one kind of letters. One backtick that has
/// no other half is meant to be there.
pub fn bare(words: &str) -> String {
    if words.matches('`').count().is_multiple_of(2) { words.replace('`', "") } else { words.into() }
}

/// The parts of a text in which `backticks` set something apart: every second one is that. One without its other half
/// is only a backtick.
fn set_apart(words: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = words.split('`').collect();
    (parts.len() >= 3 && !parts.len().is_multiple_of(2)).then_some(parts)
}

/// A text in which `backticks` set a command or a path apart. Both stay on one line if they fit there,
/// so this is not for what can be selected: there are other spaces in it, and joints that nobody sees.
pub fn prose(p: Paint, words: &str) -> El {
    let words = &*together(words);
    let Some(parts) = set_apart(words) else { return text(words) };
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
    let Some(parts) = set_apart(words) else { return text(words) };
    let (mut from, mut spans) = (0, Vec::new());
    for (i, part) in parts.iter().enumerate() {
        if !i.is_multiple_of(2) {
            spans.push(rune::Span::new(from, from + part.len()).mono().size(type_::CAPTION.size));
        }
        from += part.len();
    }
    text(bare(words)).spans(spans)
}

/// Has `e`, which says `words`, on one line that is cut off where there is no room. A single name,
/// such as of a package or a file, is cut in its middle: many begin alike, and differ in how they end.
pub fn one_line(e: El, words: &str) -> El {
    if words.contains(char::is_whitespace) { e.truncate() } else { e.truncate_middle() }
}

/// Told to whoever listens, as it changes, and not seen. Nothing is told while it is empty.
pub fn heard(words: String) -> El {
    el().key("said").absolute(0.0, 0.0).size(1.0, 1.0).role("status").label(words)
}

/// With a capital, to begin a sentence with.
pub fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::super::NAME;
    use super::super::tips::height;
    use super::*;
    use atmos_protocol::Hub;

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

    /// The hints that stand beside a control, on all pages, as atmosd's own tests have recorded them.
    fn hints() -> Vec<&'static str> {
        let pages = include_str!("../../../backend/internal/pages/testdata/pages.txt");
        let (mut all, mut beside) = (Vec::new(), false);
        for line in pages.lines() {
            if let Some(item) = line.strip_prefix("- ") {
                beside = item.starts_with("setting ") || item.starts_with("button ");
            }
            all.extend(line.strip_prefix("  hint: ").filter(|_| beside));
        }
        assert!(all.len() > 100, "{}", all.len());
        all
    }

    /// Nothing gets higher by it, however narrow it is.
    #[test]
    fn what_is_kept_together_takes_no_more_lines() {
        // What stands below the title of a page has all of its width.
        let abouts = Hub::ALL.iter().map(|hub| (hub.about(), 300));
        for (words, narrowest) in hints().into_iter().map(|hint| (hint, 120)).chain(abouts) {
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
        for hint in hints() {
            let piece = |words: &str| rune::text::measure(words, &[], type_::HINT, Some(0.0)).0;
            let widest = together(hint).split(' ').map(piece).fold(0.0, f32::max);
            assert!(widest <= NAME, "{widest}: {hint}");
        }
    }
}

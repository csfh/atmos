//! The part of a text that a search has found.

use rune::tok::TextStyle;

use crate::ui::kit::marks::marks;

/// The part of a detail that says why a search found it, in this room: around the first word of the query that is
/// in the detail, and in none of the texts that are `seen` anyway. None if there is no such word.
pub fn passage(detail: &str, seen: &[&str], query: &str, room: f32, font: TextStyle) -> Option<String> {
    let fits = |words: &str| rune::text::advance(words, font) <= room;
    let place = |words: &str, asked: &str| marks(words, asked, 1).first().copied();
    let unseen = |asked: &&str| !seen.iter().any(|words| place(words, asked).is_some());
    let (from, to) = query.split_whitespace().filter(unseen).find_map(|asked| place(detail, asked))?;
    let part = |from: usize, to: usize| {
        let before = if from > 0 { "…" } else { "" };
        match detail[from..to].trim_end_matches([' ', ',', '·']) {
            words if to < detail.len() => format!("{before}{words}…"),
            _ => format!("{before}{}", &detail[from..to]),
        }
    };
    // Words, and the folders of a path.
    let starts = detail[..from].char_indices().rev().filter_map(|(at, c)| match c {
        ' ' => Some(at + 1),
        '/' => Some(at),
        _ => None,
    });
    let mut ends = detail[to..].match_indices([' ', '/']).map(|(at, _)| to + at).chain([detail.len()]);
    let word = ends.clone().next().unwrap_or(detail.len());
    // As much before it as there is room for, and then after it. Of a word that is too long, what was found.
    let start = starts.chain([0]).take_while(|&start| fits(&part(start, word))).last();
    let Some(start) = start else { return Some(format!("…{}", &detail[from..])) };
    let mut end = word;
    while let Some(next) = ends.next().filter(|&next| fits(&part(start, next))) {
        end = next;
    }
    Some(part(start, end))
}

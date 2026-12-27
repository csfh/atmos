//! What was typed, standing out in what a search shows.

use rune::{El, text};

use crate::theme::Paint;

/// A text in the results of a search, with what was typed standing out. A color leaves the text as
/// wide as it was, unlike bold letters. `least` is how many letters mean something in the middle of
/// a word.
pub fn marked(p: Paint, words: &str, query: &str, least: usize) -> El {
    let marks = marks(words, query, least).into_iter();
    text(words).spans(marks.map(|(from, to)| rune::Span::new(from, to).color(p.accent_text)).collect::<Vec<_>>())
}

/// Where the words of a query are in a name, as byte ranges from first to last: where a word starts
/// with one, or else in the middle of a word, if they have `least` letters. "wifi" is in "Wi-Fi" too.
pub fn marks(name: &str, query: &str, least: usize) -> Vec<(usize, usize)> {
    // Of the same length, which `to_lowercase` may not be.
    let name = name.to_ascii_lowercase();
    let find = |asked: &str| {
        let all: Vec<usize> = name.match_indices(asked).map(|(at, _)| at).collect();
        let starts = |at: &&usize| !name[..**at].ends_with(char::is_alphanumeric);
        let at = all.iter().find(starts).or(all.first().filter(|_| asked.len() >= least));
        at.map(|at| (*at, at + asked.len())).or_else(|| run_together(&name, asked))
    };
    let mut marks: Vec<_> = query.to_lowercase().split_whitespace().filter_map(find).collect();
    marks.sort();
    marks.dedup_by(|next, last| {
        let meet = next.0 <= last.1;
        if meet {
            last.1 = last.1.max(next.1);
        }
        meet
    });
    marks
}

/// Where a name has `asked` from the start of a word on, but for the spaces and signs in between.
fn run_together(name: &str, asked: &str) -> Option<(usize, usize)> {
    // Less than this is no word that goes on in the next.
    if asked.chars().count() < 3 {
        return None;
    }
    let starts = name.char_indices().filter(|(at, _)| !name[..*at].ends_with(char::is_alphanumeric));
    starts.filter(|(_, c)| c.is_alphanumeric()).find_map(|(from, _)| {
        let mut letters = name[from..].char_indices().filter(|(_, c)| c.is_alphanumeric());
        let mut end = from;
        asked
            .chars()
            .all(|want| {
                letters.next().is_some_and(|(at, c)| {
                    end = from + at + c.len_utf8();
                    c == want
                })
            })
            .then_some((from, end))
    })
}

//! Telling why something was found.

use super::index::what_it_is;
use super::query::telling;
use crate::hub::Hub;
use crate::pages::{Found, hint_of};
use crate::phrases::raised;

/// What a page is found by when its name doesn't say so: what its description lists that has a word of the
/// query which isn't in the name, or else all of the description, as for "earbuds". It is no longer than
/// `fits` allows, if one of the two isn't.
pub fn told_by(hub: Hub, query: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    let query = telling(query);
    let unsaid: Vec<&str> = query.split_whitespace().filter(|word| marks(hub.label(), word, 3).is_empty()).collect();
    if unsaid.is_empty() {
        return None;
    }
    let whole = hub.description();
    let listed = whole.trim_end_matches('.').split(", ").map(|part| part.trim_start_matches("and "));
    let has = |part: &&str| unsaid.iter().any(|word| !marks(part, word, 5).is_empty());
    // Of "Installed packages and updates" one of the two.
    let half = |part: &'static str| if fits(part) { part } else { part.split(" and ").find(has).unwrap_or(part) };
    let part = listed.into_iter().find(has).map(half);
    Some(match part {
        Some(part) if !fits(whole) => raised(part),
        _ => whole.into(),
    })
}

/// What a setting is found by when neither its name nor its place says so: the sentence below its name that has
/// a word of the query, and as many of its words around that one as `fits` allows.
pub fn found_in(found: &Found, query: &str, fits: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let key = found.key.as_ref().filter(|_| found.thing.is_none())?;
    let has = |text: &str, word: &str| !marks(text, word, 5).is_empty();
    let query = telling(query);
    let around = [found.name(), found.section, found.hub.label()];
    let mut unsaid = query.split_whitespace().filter(|word| !around.iter().any(|text| has(text, word)));
    let hint = what_it_is(hint_of(found.hub, key));
    let (sentence, asked) = unsaid.find_map(|word| Some((hint.split(". ").find(|part| has(part, word))?, word)))?;
    let sentence = sentence.trim().trim_end_matches('.');
    let words: Vec<&str> = sentence.split(' ').collect();
    let at = words.iter().position(|word| has(word, asked))?;
    let part = |from: usize, to: usize| {
        let [before, after] = [from > 0, to < words.len()].map(|cut| if cut { "…" } else { "" });
        let part = words[from..to].join(" ");
        format!("{before}{}{after}", if to < words.len() { part.trim_end_matches(',') } else { &part })
    };
    // From as far before it as there is room for, on to as far after it.
    let from = (0..=at).find(|&from| fits(&part(from, at + 1)))?;
    let to = (at + 1..=words.len()).rev().find(|&to| fits(&part(from, to)))?;
    Some((part(from, to), sentence.to_string()))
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

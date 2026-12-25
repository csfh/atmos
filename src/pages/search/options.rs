//! Finding an option of a menu.

use super::matching::{nearly, resembles, unaccented};
use crate::metrics::Offered;

/// The options of a menu that have every word of a query, or else have them but for a typo. Whole words come
/// first, then what words begin with, and last what is within them. Of those that fit alike, the ones that are
/// called so come before those that have it among their other names, in the order of the menu. A few letters
/// within a word are only looked for when nothing fits better, or "us" would find Russian too.
pub fn options<'a>(all: &'a [Offered], query: &str) -> Vec<&'a Offered> {
    let query = unaccented(query);
    if query.trim().is_empty() {
        return all.iter().collect();
    }
    let rank = |label: &str, also: &str| {
        let each = query
            .split_whitespace()
            .map(|asked| fitness(label, asked).into_iter().chain(fitness(also, asked).map(|fit| fit + 1)).min());
        // As good as the word that fits worst.
        each.collect::<Option<Vec<_>>>()?.into_iter().max()
    };
    let names: Vec<_> = all.iter().map(|o| (unaccented(&o.label), unaccented(&o.also))).collect();
    let mut found: Vec<_> = all
        .iter()
        .zip(&names)
        .filter_map(|(o, (label, also))| Some(((rank(label, also)?, *label != query.trim()), o)))
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    let short =
        query.split_whitespace().all(|asked| asked.chars().count() <= 3 && asked.chars().all(char::is_alphabetic));
    if short && found.first().is_some_and(|((rank, _), _)| *rank < INSIDE) {
        found.retain(|((rank, _), _)| *rank < INSIDE);
    }
    if found.is_empty() {
        let by = |fits: &dyn Fn(&str, &str) -> bool| -> Vec<_> {
            all.iter().zip(&names).filter(|(_, (label, also))| fits(label, also)).map(|(o, _)| o).collect()
        };
        let mut near = by(&|label, _| nearly(label, &query));
        if near.is_empty() {
            near = by(&|_, also| nearly(also, &query));
        }
        return if near.is_empty() { by(&|label, _| resembles(label, &query)) } else { near };
    }
    found.into_iter().map(|(_, o)| o).collect()
}

/// How little an option fits that has what was typed in the middle of a word.
const INSIDE: usize = 4;

/// How well a word that was typed fits a text, from 0 where that has it as a whole word.
fn fitness(text: &str, asked: &str) -> Option<usize> {
    let edge = |next: Option<char>| !next.is_some_and(char::is_alphanumeric);
    let fits = text.match_indices(asked).map(|(at, _)| {
        match (edge(text[..at].chars().next_back()), edge(text[at + asked.len()..].chars().next())) {
            (true, true) => 0,
            (true, false) => 2,
            (false, _) => INSIDE,
        }
    });
    fits.min()
}

/// Which other name of an option has what was typed, where the one it goes by doesn't: "Mumbai" of Kolkata.
pub fn known_as<'a>(option: &'a Offered, query: &str) -> Option<&'a str> {
    let (label, query) = (unaccented(&option.label), unaccented(query));
    let missing = |asked: &&str| fitness(&label, asked).is_none_or(|fit| fit >= INSIDE);
    let asked: Vec<&str> = query.split_whitespace().filter(missing).collect();
    if asked.is_empty() {
        return None;
    }
    let names = || option.also.split(", ").filter(|name| !name.is_empty());
    let fits = |name: &str| asked.iter().map(|asked| fitness(&unaccented(name), asked)).collect::<Option<Vec<_>>>();
    let whole = asked.join(" ");
    let own = asked.iter().all(|asked| label.contains(asked));
    let best = names()
        .filter_map(|name| Some(((fits(name)?.into_iter().max()?, unaccented(name) != whole), name)))
        .filter(|((fit, _), _)| !own || *fit < INSIDE)
        .min_by_key(|(rank, _)| *rank);
    match best {
        Some((_, name)) => Some(name),
        None if own || nearly(&label, &query) => None,
        None => names().find(|name| nearly(&unaccented(name), &whole)),
    }
}

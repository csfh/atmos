//! Going through the entries of a list: gathering, telling apart, and searching them.

use std::collections::{HashMap, HashSet};

use super::{Entry, Series};
use crate::pages::chords::{Chord, only_keys};
use crate::pages::search::resembles;

/// These with a single row for each series, and below their headings.
pub fn gathered(all: Vec<&Entry>) -> Vec<&Entry> {
    let row = |entry| match entry {
        &Entry { series: Series::Later, .. } => None,
        Entry { series: Series::First(row), .. } => Some(&**row),
        entry => Some(entry),
    };
    all.into_iter().flat_map(|entry| entry.heading.as_deref().into_iter().chain(row(entry))).collect()
}

/// Tells entries with the same title apart: by what only some of them have in their detail, like
/// the number of a process, or else by their place among them.
pub fn tell_apart(all: &mut [Entry]) {
    let mut same: HashMap<&str, Vec<usize>> = HashMap::new();
    // Those of a device say themselves of which.
    for (i, entry) in all.iter().enumerate().filter(|(_, entry)| entry.apart.is_empty()) {
        same.entry(entry.title.trim()).or_default().push(i);
    }
    let same: Vec<_> = same.into_values().filter(|same| same.len() > 1).collect();
    for same in same {
        let parts = |i: usize| all[i].detail.split(" · ");
        let shared = parts(same[0]).filter(|part| same.iter().all(|&i| parts(i).any(|p| p == *part)));
        let shared: Vec<&str> = shared.collect();
        let own = |&i: &usize| parts(i).filter(|part| !shared.contains(part)).collect::<Vec<_>>().join(", ");
        let mut apart: Vec<String> = same.iter().map(own).collect();
        let different: HashSet<&String> = apart.iter().filter(|own| !own.is_empty()).collect();
        if different.len() < same.len() {
            apart = (1..=same.len()).map(|n| format!("{n} of {}", same.len())).collect();
        }
        for (i, apart) in same.into_iter().zip(apart) {
            all[i].apart = apart;
        }
    }
}

/// The rows that a list's own search finds for a lower-case query. If none has every word, those that do but
/// for a typo. Shortcuts are found by their keys, too, the ones with just these first.
pub fn sought<'a>(all: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    sought_in(&all.iter().collect::<Vec<_>>(), query)
}

/// The same in the rows of more than one list.
pub fn sought_in<'a>(all: &[&'a Entry], query: &str) -> Vec<&'a Entry> {
    let by_keys = |chord: &Chord| {
        let rank = |entry: &&'a Entry| Some((entry.keys.iter().filter_map(|keys| chord.rank(keys)).min()?, *entry));
        let mut found: Vec<(_, &'a Entry)> = all.iter().filter_map(rank).collect();
        found.sort_by_key(|(rank, _)| *rank);
        found
    };
    let chord = Chord::of(query).filter(|_| all.iter().any(|entry| !entry.keys.is_empty()));
    let begun = chord.as_ref().map(by_keys).unwrap_or_default();
    let whole: Vec<&Entry> = begun.iter().filter(|(rank, _)| *rank < 2).map(|(_, entry)| *entry).collect();
    if !whole.is_empty() || begun.is_empty() && chord.is_some_and(|chord| chord.is_sure() || only_keys(query).is_some())
    {
        return whole;
    }
    // What is half typed may become a key or a word.
    let mut found: Vec<&Entry> = begun.into_iter().map(|(_, entry)| entry).collect();
    let by_words =
        all.iter().copied().filter(|entry| entry.matches(query) && !found.iter().any(|had| std::ptr::eq(*had, *entry)));
    let by_words: Vec<&Entry> = by_words.collect();
    found.extend(by_words);
    if !found.is_empty() || query.is_empty() {
        return found;
    }
    let single = Chord::single(query).map(|chord| by_keys(&chord)).unwrap_or_default();
    if !single.is_empty() {
        return single.into_iter().map(|(_, entry)| entry).collect();
    }
    let near: Vec<&Entry> = all.iter().copied().filter(|entry| entry.nearly_matches(query)).collect();
    if near.is_empty() { all.iter().copied().filter(|entry| resembles(&entry.title, query)).collect() } else { near }
}

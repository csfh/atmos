//! Finding pages and settings.

use std::cell::RefCell;
use std::thread::LocalKey;

use super::index::{PLACES, Place, plain};
use super::matching::{Means, is_all_of, mistyped, slipped, within};
use super::query::{ASKING, is_aside, joined, subject, whole};
use crate::hub::Hub;
use crate::pages::Found;

/// How many settings search lists, after the pages.
pub const MOST: usize = 24;

/// What was last found, and for what. Pages and settings are always the same, and the window asks for each
/// frame.
type Last = RefCell<Option<(String, Vec<Found>)>>;

/// What was found for this query the last time, or else what is found now.
fn once(last: &'static LocalKey<Last>, query: &str, find: fn(&str) -> Vec<Found>) -> Vec<Found> {
    let known = last.with_borrow(|last| last.as_ref().filter(|(of, _)| of == query).map(|(_, found)| found.clone()));
    known.unwrap_or_else(|| {
        let found = find(query);
        last.set(Some((query.into(), found.clone())));
        found
    })
}

/// Finds pages and settings that have every word of the query, or else the ones that have them but for a
/// typo, or have the most of it. Pages come first, and names before descriptions.
pub fn find(query: &str) -> Vec<Found> {
    thread_local!(static LAST: Last = const { RefCell::new(None) });
    once(&LAST, query, look_for)
}

/// The same without what only has the most of it, or has it but for a typo.
pub fn finding(query: &str) -> Vec<Found> {
    thread_local!(static LAST: Last = const { RefCell::new(None) });
    once(&LAST, query, |query| meant(subject(query)))
}

pub(super) fn look_for(query: &str) -> Vec<Found> {
    // "Move the bar" is not about the apps in "the" dock. As the last word it may become "theme".
    let words: Vec<&str> = query.split_whitespace().collect();
    let last = words.len().saturating_sub(1);
    let said = words.iter().enumerate().filter(|(i, word)| *i == last || !word.eq_ignore_ascii_case("the"));
    let query = &*said.map(|(_, word)| *word).collect::<Vec<_>>().join(" ");
    let all = whole(query);
    let mut found = look_for_subject(subject(query));
    // "Restore settings" is about what has both words, though most of what is found is a setting.
    let called = |found: &Found| {
        let place = PLACES.iter().find(|place| place.found == *found);
        place.is_some_and(|p| all.iter().all(|asked| p.label.iter().chain(&p.also).any(|word| word == asked)))
    };
    if subject(query) != query {
        found.sort_by_key(|found| !called(found));
    }
    found
}

fn look_for_subject(query: &str) -> Vec<Found> {
    let guess = |found: Vec<Found>, by: fn(&str) -> Vec<Found>| if found.is_empty() { by(query) } else { found };
    let found = guess(meant(query), |query| by(query, &[mistyped]));
    let found = guess(found, misspelled);
    guess(found, |query| closest(&joined(&whole(query))))
}

/// What fits a query. Where that only tells of it, what is called so without the words that say that somebody
/// wants to do something: "change password" is the password, and not what else makes changes without one.
fn meant(query: &str) -> Vec<Found> {
    let found = fitting(query);
    if any_called(&found, query) {
        return found;
    }
    let without = |aside: fn(&str) -> bool| {
        let about: Vec<&str> = query.split_whitespace().filter(|word| !aside(&word.to_lowercase())).collect();
        about.join(" ")
    };
    // "Why does my screen turn off" is about a screen that turns off, not about any screen.
    let asked = without(|word| ASKING.contains(&word));
    if asked != query && !plain(&asked).is_empty() {
        let named = fitting(&asked);
        if any_called(&named, &asked) {
            return named;
        }
    }
    let about = without(is_aside);
    if about == query || plain(&about).is_empty() {
        return found;
    }
    let mut named = fit(&about);
    if !any_called(&named, &about) {
        // It begins "settings", which most of these are.
        let set = query.split_whitespace().next().is_some_and(|word| word.eq_ignore_ascii_case("set"));
        return if set && !named.is_empty() { named } else { found };
    }
    // The setting is what to do something with, and not a page that only tells of it, nor any page where a
    // setting is called just that.
    let said = plain(&about);
    let exact = |found: &Found| found.key.is_some() && plain(found.label).iter().all(|word| said.contains(word));
    let exact = named.iter().any(exact);
    named.retain(|found| found.key.is_some() || !exact && any_called(std::slice::from_ref(found), &about));
    named
}

/// Finds pages and settings that have every word of the query.
pub fn fitting(query: &str) -> Vec<Found> {
    thread_local!(static LAST: Last = const { RefCell::new(None) });
    once(&LAST, query, fit)
}

pub(super) fn fit(query: &str) -> Vec<Found> {
    if plain(query).is_empty() {
        return Hub::ALL.iter().map(|&hub| Found::page(hub)).collect();
    }
    // The middle of a word is only looked at when no word begins like that.
    by(query, &[|asked, word| word.starts_with(asked), within])
}

/// Whether one of these pages and settings is called what is asked for, or also called that. The others only
/// tell of it.
pub fn any_called(found: &[Found], query: &str) -> bool {
    let query = subject(query);
    let (parts, whole) = (plain(query), whole(query));
    let ways = [&joined(&whole), &whole, &parts];
    let begins = |words: &[String], asked: &String| words.iter().any(|word| word.starts_with(asked.as_str()));
    let called = |place: &Place| {
        let own = |asked: &String| begins(&place.label, asked) || begins(&place.also, asked);
        let fits = |words: &[String]| words.iter().any(own) && words.iter().all(|w| own(w) || begins(&place.page, w));
        ways.iter().any(|words| fits(words))
    };
    PLACES.iter().filter(|place| found.contains(&place.found)).any(called)
}

/// Finds what has every word of the query, in the first of these ways that finds anything.
pub(super) fn by(query: &str, ways: &[Means]) -> Vec<Found> {
    let (parts, whole) = (plain(query), whole(query));
    let joined = joined(&whole);
    // Mostly they are the same.
    let mut queries = vec![&joined, &whole, &parts];
    queries.dedup();
    let tries = ways.iter().flat_map(|means| queries.iter().map(|query| (*query, *means)));
    tries.map(|(query, means)| search(query, means)).find(|found| !found.is_empty()).unwrap_or_default()
}

/// The places that have the most telling words of a query, for one that no place has all of: of
/// "change wallpaper" that is the wallpaper. The fewer places have a word, the more it tells.
fn closest(query: &[String]) -> Vec<Found> {
    let mut fits = vec![0.0; PLACES.len()];
    let telling = |word: &&String| word.chars().count() >= 3 && !is_aside(word);
    for asked in query.iter().filter(telling) {
        let has = |words: &[String]| words.iter().any(|word| word.starts_with(asked.as_str()));
        let part = |place: &Place| match () {
            () if has(&place.label) => 1.0,
            // Of two that fit alike, the one that is called so.
            () if has(&place.also) => 0.95,
            () if has(&place.about) => 0.5,
            () => 0.0,
        };
        let parts: Vec<f64> = PLACES.iter().map(part).collect();
        // Not by as much as it is rarer, or a word in one description would beat two names.
        let rare = (parts.iter().filter(|part| **part > 0.0).count() as f64).sqrt();
        fits.iter_mut().zip(parts).filter(|(_, part)| *part > 0.0).for_each(|(fit, part)| *fit += part / rare);
    }
    let best = fits.iter().copied().fold(0.0, f64::max);
    let mut found: Vec<_> = PLACES.iter().zip(fits).filter(|(_, fit)| *fit > 0.0 && *fit >= best * 0.6).collect();
    // Pages are listed before settings.
    found.sort_by(|(a, x), (b, y)| a.found.key.is_some().cmp(&b.found.key.is_some()).then(y.total_cmp(x)));
    found.into_iter().take(MOST).map(|(place, _)| place.found.clone()).collect()
}

fn search(query: &[String], means: Means) -> Vec<Found> {
    let named = PLACES.iter().any(|place| {
        place.found.key.is_some() && rank(place, &place.closely, query, means).is_some_and(|rank| rank <= 1)
    });
    let mut found: Vec<_> = PLACES
        .iter()
        .filter_map(|place| {
            // Whole words first: "ai" is what one page is about, and how "airpods" begins.
            let whole = query.iter().all(|asked| place.label.contains(asked) || place.also.contains(asked));
            // Of several, the one that is mostly called so: a "timer" is a reminder before it is a schedule.
            let mostly = matches!(query, [asked] if place.also.first() == Some(asked));
            let about = if named && place.found.key.is_some() { &place.closely } else { &place.about };
            let setting = place.found.key.is_some();
            let exact = setting && is_all_of(&place.label, query);
            Some(((setting, !exact, rank(place, about, query, means)?, !whole, !mostly), &place.found))
        })
        .collect();
    // Pages come first. But a setting that is called just that is what is meant, rather than a page that only tells
    // of it, or that it is on.
    let exact: Vec<Hub> = found.iter().filter(|((_, no, ..), _)| !no).map(|(_, found)| found.hub).collect();
    let page_first = |place: &Place| {
        let all = |words: &[String]| query.iter().all(|asked| words.iter().any(|word| means(asked, word)));
        place.found.key.is_none()
            && (all(&place.label) || all(&place.also) && !exact.contains(&place.found.hub))
            && found.iter().any(|(_, found)| **found == place.found)
    };
    let settings_first = !exact.is_empty() && !PLACES.iter().any(page_first);
    found.sort_by_key(|((setting, no, fit, part, other), _)| (*setting != settings_first, *no, *fit, *part, *other));
    // The list that a page is all about, by the same name, is no other place.
    let pages: Vec<_> = found.iter().filter(|(_, found)| found.key.is_none()).map(|(_, found)| found.hub).collect();
    let its_list = |found: &Found| {
        found.key.as_ref().is_some_and(|key| key.starts_with("list ")) && found.label == found.hub.label()
    };
    found.retain(|(_, found)| !(its_list(found) && pages.contains(&found.hub)));
    let pages = found.iter().filter(|(_, found)| found.key.is_none()).count();
    found.into_iter().take(pages + MOST).map(|(_, found)| found.clone()).collect()
}

/// How well a place fits, from 0. None when it doesn't.
pub(super) fn rank(place: &Place, about: &Vec<String>, query: &[String], means: Means) -> Option<usize> {
    let has = |among: &[&Vec<String>], asked: &String| among.iter().any(|words| words.iter().any(|w| means(asked, w)));
    let all = |among: &[&Vec<String>]| query.iter().all(|asked| has(among, asked));
    let Place { label, also, page, .. } = place;
    // "Themes" is the theme before what else has themes in its name.
    let is = |(asked, word): (&String, &String)| asked == word || asked.strip_suffix('s') == Some(word);
    if label.len() == query.len() && query.iter().zip(label).all(is) {
        return Some(0);
    }
    if label.first().is_some_and(|first| means(&query[0], first)) && all(&[label]) {
        return Some(0);
    }
    let own = [label, also, about];
    // "Window border" is the border before what else there is of windows and borders.
    let said = plain(place.found.label).iter().all(|word| query.iter().any(|asked| means(asked, word)));
    if said && place.found.key.is_some() && all(&[label, also, page]) {
        return Some(0);
    }
    (1..=3).find(|&n| all(&own[..n])).or_else(|| {
        (all(&[label, also, about, page]) && query.iter().any(|asked| has(&[label, also], asked))).then_some(4)
    })
}

/// Finds what is called what is asked for but for a letter near the start of a word, or in a short one. Only
/// names are looked at: among all that is told of them, some word is always close.
fn misspelled(query: &str) -> Vec<Found> {
    let query = whole(query);
    let means: Means = |asked, word| word.starts_with(asked) || slipped(asked, word);
    let called =
        |place: &&Place| query.iter().all(|asked| place.label.iter().chain(&place.also).any(|word| means(asked, word)));
    let named: Vec<_> = PLACES.iter().filter(called).map(|place| &place.found).collect();
    let mut found = if named.is_empty() { Vec::new() } else { search(&query, means) };
    found.retain(|found| named.contains(&found));
    found
}

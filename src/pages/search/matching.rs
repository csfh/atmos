//! Whether what was typed means a word: as it is, as a part of it, or but for a typo.

use super::index::plain;

/// Whether a word of the query means a word of a place.
pub(super) type Means = fn(&str, &str) -> bool;

/// Whether a word has another in it. Of four letters or less that is chance: there is a "lid" in "solid", and a
/// "ping" in "typing".
pub(super) fn within(asked: &str, word: &str) -> bool {
    asked.chars().count() > 4 && word.contains(asked)
}

/// In lower case and without accents, as names are typed on a keyboard that has none.
pub(super) fn unaccented(text: &str) -> String {
    let plain = |c: char| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ț' => 't',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        '’' => '\'',
        '−' => '-',
        _ => c,
    };
    // "İ" becomes two characters in lower case, of which one is only the dot.
    text.to_lowercase().chars().filter(|&c| c != '\u{307}').map(plain).collect()
}

/// Whether a text has every word of a lower-case query, but for a typo in some.
pub fn nearly(text: &str, query: &str) -> bool {
    let slipped =
        |asked: &str| text.split(|c: char| !c.is_alphanumeric()).any(|word| !word.is_empty() && mistyped(asked, word));
    let mut parts = query.split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()).peekable();
    parts.peek().is_some() && parts.all(|asked| text.contains(asked) || slipped(asked))
}

/// Whether a query is a whole name, though its words may still be typed. Two letters are of too many.
pub(super) fn is_all_of(name: &[String], query: &[String]) -> bool {
    let long = query.iter().any(|asked| asked.chars().count() > 2);
    long && name.len() == query.len() && query.iter().zip(name).all(|(asked, word)| word.starts_with(asked.as_str()))
}

/// Whether a name has every word of a query but for a slip near the start of some, which `nearly` doesn't
/// forgive.
pub fn resembles(name: &str, query: &str) -> bool {
    close(&plain(name), &plain(query))
}

/// The same of their words. There are a lot of names, and to a short word one is always close.
pub(super) fn close(name: &[String], asked: &[String]) -> bool {
    let near = |asked: &str, word: &str| asked.chars().count() >= 5 && slipped(asked, word);
    let has = |asked: &String| name.iter().any(|word| word.starts_with(asked.as_str()) || near(asked, word));
    !asked.is_empty() && asked.iter().all(has)
}

/// Whether `asked` is the start of `word`, or all of it if it is short, but for one slip anywhere: a letter
/// left out, two swapped, or in longer words one too many or a wrong one. A wrong one says the least, or
/// "printer" would be a pointer.
pub(super) fn slipped(asked: &str, word: &str) -> bool {
    let (asked, word): (Vec<_>, Vec<_>) = (asked.chars().collect(), word.chars().collect());
    let long = asked.len();
    let at = asked.iter().zip(&word).take_while(|(a, b)| a == b).count();
    if long < 4 || at == long || at == word.len() || at == 0 && long < 6 {
        return false;
    }
    let (rest, left) = (&asked[at..], &word[at..]);
    let fits = |rest: &[char], left: &[char]| if long < 5 { left == rest } else { left.starts_with(rest) };
    let swapped =
        matches!((rest, left), ([a, b, rest @ ..], [c, d, left @ ..]) if a == d && b == c && fits(rest, left));
    fits(rest, &left[1..])
        || swapped
        || long >= 6 && fits(&rest[1..], left)
        || long >= 8 && fits(&rest[1..], &left[1..])
}

/// Whether `asked` is the start of `word` but for one letter that is wrong, missing or too many,
/// or two that are swapped. The first two letters are right, or "printer" would be a pointer.
pub(super) fn mistyped(asked: &str, word: &str) -> bool {
    // In a short word, one letter is too much of it.
    if asked.len() < 5 || !asked.chars().take(2).eq(word.chars().take(2)) {
        return false;
    }
    let (asked, word): (Vec<_>, Vec<_>) = (asked.chars().collect(), word.chars().collect());
    let at = asked.iter().zip(&word).take_while(|(a, b)| a == b).count();
    let (rest, left) = (&asked[at..], &word[at..]);
    let starts = |rest: &[char], left: &[char]| left.starts_with(rest);
    match (rest, left) {
        ([], _) => true,
        (_, []) => rest.len() == 1,
        ([_, a @ ..], [_, b @ ..]) => {
            starts(a, b)
                || starts(rest, b)
                || starts(a, left)
                || matches!((rest, left), ([a, b, rest @ ..], [c, d, left @ ..]) if a == d && b == c && starts(rest, left))
        }
    }
}

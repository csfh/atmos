//! Sentences, of which the beginning says something by itself.

/// More letters than this in a name are a lot of room to leave empty.
const LONG_NAME: usize = 12;

/// Whether this is what something is called, such as a file, a variable or what is quoted, and no word of a language.
fn is_a_name(word: &str) -> bool {
    let within = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '“');
    within.contains(['/', '_', ':', '.', '“']) || within.contains(|c: char| c.is_ascii_digit())
}

/// `before`, which ends as it is to be, and as many whole words of `last` as fit, if that is a sentence and
/// enough of it is left to say what it is about. A long name that comes next is what tells it from others, and is
/// there as far as there is room.
pub fn sentence_within(before: &str, last: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    // By itself it needs less, as there is nothing else to show instead.
    let (long, least) = if before.is_empty() { (2, 2) } else { (4, 3) };
    let ends: Vec<usize> = last.match_indices(' ').map(|(at, _)| at).collect();
    if ends.len() < long {
        return None;
    }
    // Neither a comma nor an open bracket before the ellipsis.
    let short = |at: usize| {
        let words = last[..at].trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')');
        format!("{before}{words}…")
    };
    let words = ends.partition_point(|at| fits(&short(*at)));
    let next = if words == 0 { 0 } else { ends[words - 1] + 1 };
    let name = &last[next..ends.get(words).copied().unwrap_or(last.len())];
    if name.chars().count() > LONG_NAME && is_a_name(name) {
        let cuts: Vec<usize> = name.char_indices().map(|(at, _)| next + at).collect();
        let letters = cuts.partition_point(|at| fits(&short(*at)));
        if letters > LONG_NAME / 2 {
            return Some(short(cuts[letters - 1]));
        }
    }
    (words >= least).then(|| short(ends[words - 1]))
}

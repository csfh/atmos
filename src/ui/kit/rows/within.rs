//! Cutting a detail to the room there is, where it can best do without.

use std::borrow::Cow;

use rune::tok::TextStyle;

use crate::pages::Detail;
use crate::theme::type_;

/// As many of the parts of a detail as fit in this room, from the first, which is always there. A part
/// that is cut off says less than nothing. Of a path at the end, as much as fits is shown from its end, if that
/// is more than the name of the file. A sentence there, or all by itself, says something without its end too.
pub fn parts_within(detail: &Detail, room: f32) -> Cow<'_, str> {
    first_within(detail, detail.count(), room)
}

/// The same for the first so many of its parts.
fn first_within(detail: &Detail, count: usize, room: f32) -> Cow<'_, str> {
    let fits = |words: &str| rune::text::advance(words, type_::HINT) <= room;
    let is_path = |words: &str| words.starts_with('/') || words.starts_with("~/");
    for i in (0..count).rev() {
        let (shown, last) = (detail.first(i + 1), detail.part(i));
        if fits(shown) {
            return shown.into();
        }
        if i == 0 {
            if is_path(shown) {
                return path_within(shown, room, type_::HINT);
            }
            return sentence_within("", shown, fits).map_or(shown.into(), Cow::Owned);
        }
        // With what is between them.
        let before = &shown[..shown.len() - last.len()];
        if is_path(last) {
            let folders = last.match_indices('/').skip(1).map(|(at, _)| &last[at..]);
            let mut ends = folders.filter(|end| end[1..].contains('/')).map(|end| format!("{before}…{end}"));
            if let Some(short) = ends.find(|words| fits(words)) {
                return short.into();
            }
        } else if let Some(short) = sentence_within(before, last, fits) {
            return short.into();
        }
    }
    "".into()
}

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
fn sentence_within(before: &str, last: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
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

/// A path in this room. The folders that it is in give way first, one after another, as most begin alike. All else
/// stays as it is, and so does one whose file name alone is too long.
pub fn path_within(path: &str, room: f32, font: TextStyle) -> Cow<'_, str> {
    let fits = |words: &str| rune::text::advance(words, font) <= room;
    let is_path = path.starts_with('/') || path.starts_with("~/");
    // Several are parted by colons, and what has a space may be a command.
    if !is_path || path.contains([' ', ':']) || fits(path) {
        return path.into();
    }
    let ends = path.match_indices('/').skip(1).map(|(at, _)| &path[at..]).filter(|end| end.len() > 1);
    ends.map(|end| format!("…{end}")).find(|end| fits(end)).map_or(path.into(), Cow::Owned)
}

/// [`parts_within`] for a detail that ends with a command, whose letters are wider than the others. One that is
/// nothing else is only shortened if it is a path: its words are none of a sentence.
pub fn code_within<'a>(detail: &'a Detail, code: &str, room: f32) -> Cow<'a, str> {
    if code == &**detail {
        return path_within(detail, room, type_::CODE);
    }
    if detail.parts().next_back() != Some(code) {
        return parts_within(detail, room);
    }
    let said = rune::text::advance(&detail[..detail.len() - code.len()], type_::HINT);
    match said + rune::text::advance(code, type_::CODE) <= room {
        true => (&**detail).into(),
        false => first_within(detail, detail.count() - 1, room),
    }
}

/// A detail that begins with a folder, in this room. The beginning of the path gives way first, as most begin
/// alike, and then the other parts, which tell those in one folder apart.
pub fn folder_within(detail: &Detail, room: f32) -> Cow<'_, str> {
    let fits = |words: &str| rune::text::advance(words, type_::HINT) <= room;
    let folder = detail.first(1);
    // From the longest to its name alone.
    let ends = |words: &str| -> Vec<String> {
        folder.match_indices('/').skip(1).map(|(at, _)| format!("…{}", &words[at..])).collect()
    };
    let whole = [detail.to_string()].into_iter().chain(ends(detail));
    let alone = [folder.to_string()].into_iter().chain(ends(folder));
    let last = ends(folder).pop();
    whole.chain(alone).find(|words| fits(words)).or(last).map_or(folder.into(), Cow::Owned)
}

/// `Old → New` in this room. Both are cut off where they are too long, as the end alone would lose what is
/// new. A part after that, such as whether it is undone, stays.
pub fn change_within(detail: &Detail, room: f32) -> Cow<'_, str> {
    const TO: &str = " → ";
    let wide = |words: &str| rune::text::advance(words, type_::HINT);
    let (change, rest) = detail.split_at(detail.first(1).len());
    let Some((was, now)) = change.split_once(TO).filter(|_| wide(detail) > room) else { return (&**detail).into() };
    let both = (room - wide(TO) - wide(rest)).max(0.0);
    // What one of them doesn't need is for the other.
    let share = |own: &str, other: &str| (both - wide(other)).max(both / 2.0).min(wide(own));
    let cut = |words: &str, room: f32| {
        if wide(words) <= room {
            return words.to_string();
        }
        let ends: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
        let short = |at: usize| format!("{}…", words[..at].trim_end());
        let fits = ends.partition_point(|at| wide(&short(*at)) <= room);
        short(ends[fits.saturating_sub(1)])
    };
    format!("{}{TO}{}{rest}", cut(was, share(was, now)), cut(now, share(now, was))).into()
}

/// The part of a detail that says why a search found it, in this room: around the first word of the query that is
/// in the detail, and in none of the texts that are `seen` anyway. None if there is no such word.
pub fn passage(detail: &str, seen: &[&str], query: &str, room: f32, font: TextStyle) -> Option<String> {
    let fits = |words: &str| rune::text::advance(words, font) <= room;
    let place = |words: &str, asked: &str| crate::pages::marks(words, asked, 1).first().copied();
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

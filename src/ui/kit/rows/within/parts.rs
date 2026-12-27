//! Several things with a dot between two, of which whole ones are left out.

use super::path::{ends, is_path, path_within};
use super::sentence::sentence_within;
use crate::theme::type_;

/// What stands between two of them.
const BETWEEN: &str = " · ";

/// All of them in one line.
pub fn joined(parts: &[String]) -> String {
    parts.join(BETWEEN)
}

fn fits(words: &str, room: f32) -> bool {
    rune::text::advance(words, type_::HINT) <= room
}

/// As many of the parts of a detail as fit in this room, from the first, which is always there. A part
/// that is cut off says less than nothing. Of a path at the end, as much as fits is shown from its end, if that
/// is more than the name of the file. A sentence there, or all by itself, says something without its end too.
pub fn parts_within(parts: &[String], room: f32) -> String {
    let fits = |words: &str| fits(words, room);
    let Some((last, before)) = parts.split_last() else { return String::new() };
    let whole = joined(parts);
    if fits(&whole) {
        return whole;
    }
    if before.is_empty() {
        if is_path(last) {
            return path_within(last, room, type_::HINT);
        }
        return sentence_within("", last, fits).unwrap_or(whole);
    }
    // With what is between them.
    let start = &whole[..whole.len() - last.len()];
    let short = if is_path(last) {
        let folders = ends(last).filter(|end| end[1..].contains('/'));
        folders.map(|end| format!("{start}…{end}")).find(|words| fits(words))
    } else {
        sentence_within(start, last, fits)
    };
    short.unwrap_or_else(|| parts_within(before, room))
}

/// [`parts_within`] for a detail that ends with a command, whose letters are wider than the others. One that is
/// nothing else is only shortened if it is a path: its words are none of a sentence.
pub fn code_within(parts: &[String], code: &str, room: f32) -> String {
    match parts.split_last() {
        Some((last, [])) if last == code => path_within(last, room, type_::CODE),
        Some((last, before)) if last == code => {
            let whole = joined(parts);
            let said = rune::text::advance(&whole[..whole.len() - code.len()], type_::HINT);
            match said + rune::text::advance(code, type_::CODE) <= room {
                true => whole,
                false => parts_within(before, room),
            }
        }
        _ => parts_within(parts, room),
    }
}

/// A detail that begins with a folder, in this room. The beginning of the path gives way first, as most begin
/// alike, and then the other parts, which tell those in one folder apart.
pub fn folder_within(parts: &[String], room: f32) -> String {
    let Some(folder) = parts.first() else { return String::new() };
    let whole = joined(parts);
    let others = &whole[folder.len()..];
    // From the longest to its name alone.
    let short = |others: &str| ends(folder).map(|end| format!("…{end}{others}")).collect::<Vec<_>>();
    let mut all = [vec![whole.clone()], short(others), vec![folder.clone()], short("")].concat();
    let at = all.iter().position(|words| fits(words, room)).unwrap_or(all.len() - 1);
    all.swap_remove(at)
}

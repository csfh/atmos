//! Paths, of which the end says the most.

use rune::tok::TextStyle;

/// Whether this is one, from the root or from the home folder.
pub fn is_path(words: &str) -> bool {
    words.starts_with('/') || words.starts_with("~/")
}

/// What is left of a path without one, two or more of the folders that it is in, down to the file with the slash
/// before it.
pub fn ends(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').skip(1).map(|(at, _)| &path[at..])
}

/// A path in this room. The folders that it is in give way first, one after another, as most begin alike. All else
/// stays as it is, and so does one whose file name alone is too long.
pub fn path_within(path: &str, room: f32, font: TextStyle) -> String {
    let fits = |words: &str| rune::text::advance(words, font) <= room;
    // Several are parted by colons, and what has a space may be a command.
    if !is_path(path) || path.contains([' ', ':']) || fits(path) {
        return path.into();
    }
    let short = ends(path).filter(|end| end.len() > 1).map(|end| format!("…{end}")).find(|end| fits(end));
    short.unwrap_or_else(|| path.into())
}

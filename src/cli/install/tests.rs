use std::path::Path;

use super::launcher::{KEYWORDS, desktop_entry};
use crate::pages::fitting;

/// Who finds Atmos by a word finds what it says in there, too.
#[test]
fn the_launcher_promises_nothing_that_is_not_there() {
    // These are all of it.
    for word in &KEYWORDS[4..] {
        assert!(!fitting(word).is_empty(), "{word}");
    }
    let entry = desktop_entry("atmos", Path::new("/home/user/.local/share/atmos/bin/atmos"));
    assert!(entry.contains("\nKeywords=omarchy;settings;") && entry.contains(";wifi;"), "{entry}");
}

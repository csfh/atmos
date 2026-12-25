//! Words with a slip in them, and what stands out in what was found.

use super::super::index::words;
use super::super::matching::mistyped;
use super::super::query::telling;
use super::super::reasons::{marks, told_by};
use super::super::settings::find;
use crate::hub::Hub;
use crate::pages::Entry;

#[test]
fn what_was_typed_is_marked() {
    for (name, query, want) in [
        ("Night light", "LIGHT", vec![(6, 11)]),
        ("Night light", "li ni", vec![(0, 2), (6, 8)]),
        // The start of a word before the middle of one.
        ("Keypad pad", "pad", vec![(7, 10)]),
        ("Bluetooth", "tooth", vec![(4, 9)]),
        ("Bluetooth", "blue bluet", vec![(0, 5)]),
        ("Displays", "s", vec![]),
        ("Processor", "cpu", vec![]),
        ("Processor", " ", vec![]),
        ("Größe", "öß", vec![(2, 6)]),
        ("1.2-1 · 23 KB", "1.2-1", vec![(0, 5)]),
        ("Wi-Fi", "wi-fi", vec![(0, 5)]),
        ("Wi-Fi", "wifi", vec![(0, 5)]),
        ("Known Wi-Fi", "wif", vec![(6, 10)]),
        ("Audio Mute", "audiomute", vec![(0, 10)]),
        ("Größe 2", "größe2", vec![(0, 9)]),
        ("Bluetooth", "to", vec![]),
        // A part of a word that isn't there is no reason to be found.
        ("package-177", "1.2-1 age", vec![(4, 7)]),
    ] {
        assert_eq!(marks(name, query, 3), want, "{query} in {name}");
    }
}

#[test]
fn what_only_asks_is_not_marked() {
    for (query, want) in [
        ("how do i change my wallpaper", "change wallpaper"),
        ("Where is the clock?", "clock"),
        ("?", "?"),
        ("night light", "night light"),
        ("do", "do"),
        ("how do i", "how do i"),
        ("", ""),
    ] {
        assert_eq!(telling(query), want);
    }
    // Nor is a result explained by it.
    assert_eq!(told_by(Hub::Bar, "where is the clock?", |words| words.len() < 20).as_deref(), Some("Its clock"));
    let marked = |name: &str, query: &str| marks(name, &telling(query), 3);
    assert_eq!(marked("Restart the bar and dock", "how do i change my wallpaper"), []);
    assert_eq!(marked("Add a wallpaper", "how do i change my wallpaper"), [(6, 15)]);
}

#[test]
fn a_typo_is_one_slip() {
    for (asked, word) in [
        ("voluem", "volume"),
        ("blutooth", "bluetooth"),
        ("volumme", "volume"),
        ("vomume", "volume"),
        ("brigt", "brightness"),
    ] {
        assert!(mistyped(asked, word), "{asked}");
    }
    for (asked, word) in
        [("vlouem", "volume"), ("volt", "volume"), ("printer", "pointer"), ("volumes on", "volume"), ("window", "wide")]
    {
        assert!(!mistyped(asked, word), "{asked}");
    }
}

#[test]
fn an_address_is_not_found_by_words_that_it_does_not_have() {
    let words = words("com.mitchellh.ghostty");
    assert!(["com", "mitchellh", "ghostty", "mitchellhghostty"].iter().all(|word| words.iter().any(|w| w == word)));
    assert!(!words.iter().any(|word| word.starts_with("commit")), "{words:?}");
}

#[test]
fn a_slip_in_a_name_is_understood_anywhere_in_it() {
    for (query, hub, label) in [
        ("pssword", Hub::Accounts, "Password"),
        ("buletooth", Hub::Bluetooth, "Bluetooth"),
        ("kayboard", Hub::Input, "Keyboard layout"),
        ("vlume", Hub::Sound, "Volume"),
        ("tehme", Hub::Appearance, "Theme"),
        ("powr", Hub::Power, "Power"),
        ("sond", Hub::Sound, "Sound"),
        ("wfi", Hub::Network, "Wi-Fi"),
    ] {
        let found = find(query);
        assert!(found.iter().take(4).any(|f| (f.hub, f.label) == (hub, label)), "{query}: {found:?}");
    }
    // What isn't here isn't taken for something else.
    for query in ["printer", "hotspot", "gps", "lid", "ping", "mail"] {
        assert!(find(query).is_empty(), "{query}: {:?}", find(query));
    }
}

#[test]
fn a_list_finds_what_is_nearly_called_that() {
    let rows = [("Spotify", "Music"), ("Firefox", "Browses the web"), ("Files", "Shows folders")];
    let rows = rows.map(|(title, detail)| Entry { title: title.into(), detail: detail.into(), ..Entry::default() });
    let found = |query| crate::pages::sought(&rows, query).iter().map(|row| row.title.as_str()).collect::<Vec<_>>();
    assert_eq!(found("psotify"), ["Spotify"]);
    assert_eq!(found("frefox"), ["Firefox"]);
    assert_eq!(found("web"), ["Firefox"]);
    // Of what is told of a row, such a slip is no part.
    assert!(found("msuic").is_empty() && found("flies on").is_empty());
}

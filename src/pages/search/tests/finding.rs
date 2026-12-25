//! Which settings and pages are found, and in what order.

use super::super::index::PLACES;
use super::super::settings::{find, fit, fitting, look_for};
use super::super::synonyms::ALSO;
use super::first;
use crate::hub::Hub;
use crate::pages::Found;

#[test]
fn every_other_name_is_of_a_place() {
    for (key, _) in ALSO {
        let known = PLACES.iter().any(|p| p.found.key.as_deref().unwrap_or(p.found.hub.slug()) == *key);
        assert!(known, "nothing is called {key}");
    }
}

#[test]
fn search_finds_settings_and_pages() {
    let has = |query, hub, label| find(query).iter().any(|f| (f.hub, f.label) == (hub, label));
    assert_eq!(first("blueto"), Some((Hub::Bluetooth, "Bluetooth")));
    assert!(has("night light", Hub::Displays, "Night light"));
    assert!(has("inner gaps", Hub::Windows, "Inner gaps"));
    assert!(has("SWAPP", Hub::Tweaks, "Swappiness"));
    assert!(find("zzz").is_empty());
    // By what a button in its row does.
    assert_eq!(first("remove the fingerprint"), Some((Hub::Security, "Fingerprint")));
    assert_eq!(first("stop recording"), Some((Hub::Capture, "Recording status")));
    assert_eq!(find("  ").len(), Hub::ALL.len());
    // Many of a thing are still that thing.
    for (query, label) in [("themes", "Theme"), ("theme", "Theme"), ("fonts", "Font"), ("borders", "Border")] {
        let setting = find(query).into_iter().find(|found| found.key.is_some());
        assert_eq!(setting.map(|found| found.label), Some(label), "{query}");
    }
}

/// "Lock, suspend, and shut down" is where to log out, and logging out is none of them.
#[test]
fn a_section_of_several_things_tells_little_of_each() {
    let labels = |query| find(query).iter().map(|found| found.label).collect::<Vec<_>>();
    assert!(!labels("suspend").contains(&"Log out"), "{:?}", labels("suspend"));
    assert!(!labels("layout").contains(&"Shadows"), "{:?}", labels("layout"));
    // Nothing is called so.
    assert!(labels("effects").contains(&"Shadows"), "{:?}", labels("effects"));
    // This section is about one thing.
    assert!(labels("keyboard").contains(&"Repeat rate"), "{:?}", labels("keyboard"));
}

#[test]
fn what_is_remembered_is_of_the_same_search() {
    for query in ["wifi", "wifi", "wifi settings", "zzz", "wifi", "blutooth", "blutooth", ""] {
        assert_eq!(find(query), look_for(query), "{query}");
        assert_eq!(fitting(query), fit(query), "{query}");
    }
}

#[test]
fn nothing_is_found_twice() {
    let mut all: Vec<_> =
        PLACES.iter().filter(|p| p.found.key.is_some()).map(|p| (p.found.hub, p.found.label)).collect();
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count);
    assert_eq!(find("wifi").iter().filter(|f| f.label == "Wi-Fi").count(), 1);
    assert_eq!(find("displays").iter().filter(|f| f.label == "Displays").count(), 1);
    // A switch by the name of its page is something else.
    assert_eq!(find("bluetooth").iter().filter(|f| f.label == "Bluetooth").count(), 2);
}

/// Words that people use for what has another name here.
#[test]
fn a_word_too_many_is_no_dead_end() {
    for (query, hub, label) in [
        ("change wallpaper", Hub::Appearance, "Wallpaper"),
        ("own photo", Hub::Appearance, "Add a wallpaper"),
        ("make text bigger", Hub::Appearance, "Text size"),
        ("set my username", Hub::Accounts, "Username"),
        ("wifi password", Hub::Network, "Connect to another network"),
        ("battery percentage", Hub::Power, "Battery level"),
        ("volume knob", Hub::Sound, "Volume"),
        ("shutdown", Hub::Power, "Shut down"),
        ("sign out", Hub::Power, "Log out"),
        ("reboot", Hub::Power, "Restart"),
        ("hide the bar", Hub::Bar, "Show the bar"),
        ("lock after 5 minutes", Hub::Idle, "Lock the screen after"),
        ("start an app on boot", Hub::Applications, "Startup apps"),
    ] {
        assert!(find(query).iter().take(3).any(|f| (f.hub, f.label) == (hub, label)), "{query}: {:?}", first(query));
    }
    // All of the words still say more than some of them.
    assert!(find("night light").iter().all(|f| f.hub == Hub::Displays));
    // Nothing is made of nothing.
    for query in ["zzz", "zzz qqq", "how to zzz"] {
        assert_eq!(first(query), None, "{query}");
    }
}

/// What is called just what is asked for comes before a page that only tells of it, or that it is on. A page
/// that is called so too stays first, as does one that is meant by the word where the setting is on another.
#[test]
fn a_setting_of_that_name_comes_before_the_page() {
    let table = [
        ("wallpaper", Hub::Appearance, "Wallpaper"),
        ("wallp", Hub::Appearance, "Wallpaper"),
        ("vpn", Hub::Network, "VPN"),
        ("volume", Hub::Sound, "Volume"),
        ("bluetooth", Hub::Bluetooth, "Bluetooth"),
        // The bar has one, but this is mostly the wallpaper.
        ("background", Hub::Appearance, "Appearance"),
        // None is called just that.
        ("mouse", Hub::Input, "Input"),
        ("uninstall", Hub::Applications, "Applications"),
    ];
    for (query, hub, label) in table {
        assert_eq!(first(query), Some((hub, label)), "{query}");
    }
    // The page is still there.
    assert!(find("wallpaper").contains(&Found::page(Hub::Appearance)));
}

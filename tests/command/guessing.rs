//! What somebody gets who doesn't know what something is called.

use std::fs;
use std::time::Duration;

use atmos::cli::Atmosd;
use serde_json::json;

use super::{Home, made_up};

/// Who guesses the name of a page or a command is told what it is called, in a line or a few, and not all there
/// is. Nothing is done on a guess.
#[test]
fn a_guess_leads_to_the_name() {
    let home = Home::new("guess");
    let _running = made_up(&home);
    let told = |said: &str| -> Vec<String> {
        let lines = said.lines().filter_map(|line| line.strip_prefix("  atmos "));
        lines.map(|line| line.split_whitespace().next().unwrap_or_default().to_string()).collect()
    };
    for (guess, names) in [
        (&["wifi"][..], &["network"][..]),
        (&["Wi-Fi"], &["network"]),
        (&["storage"], &["disks"]),
        (&["night", "light"], &["displays"]),
        (&["dispalys"], &["displays"]),
        (&["instal"], &["install"]),
        (&["reset", "now"], &["reset"]),
        (&["upgrade"], &["update", "software", "system"]),
        (&["service", "begin"], &["service"; 7]),
        (&["zzz"], &[]),
    ] {
        let said = home.refused(guess);
        assert_eq!(told(&said), names, "{guess:?}: {said}");
        assert_eq!(said.contains("Did you mean:"), !names.is_empty(), "{guess:?}");
        assert!(said.trim_end().ends_with("All commands and pages: atmos help"), "{guess:?}");
    }
    assert!(home.installed().is_empty());
}

/// Without atmosd nothing is known of the pages, and a slip in a command is still told.
#[test]
fn a_guess_without_atmosd_leads_to_the_help() {
    let home = Home::new("guess-alone");
    assert!(!home.refused(&["wifi"]).contains("Did you mean"));
    assert!(home.refused(&["instal"]).contains("Did you mean"));
}

/// Whoever looks for these words in the launcher gets Atmos, so Atmos has to have something for each.
#[test]
fn the_launcher_promises_nothing_that_is_not_there() {
    let home = Home::new("promises");
    home.atmos(&["install"]);
    let entry = fs::read_to_string(home.0.join(".local/share/applications/atmos.desktop")).unwrap();
    let words: Vec<_> = entry.lines().find_map(|line| line.strip_prefix("Keywords=")).unwrap().split(';').collect();
    assert_eq!(words[..4], ["omarchy", "settings", "preferences", "control panel"], "these are all of it");
    let words = words[4..].iter().filter(|word| !word.is_empty());

    let home = Home::new("kept");
    let _running = made_up(&home);
    let mut atmosd = Atmosd::at(&home.0.join("run/atmos/atmosd.sock"), Duration::from_secs(10)).unwrap();
    let mut finds = |word: &str| atmosd.ask(json!({"op": "search", "key": word})).unwrap()["results"][0].is_object();
    let nothing: Vec<_> = words.filter(|word| !finds(word)).collect();
    assert!(nothing.is_empty(), "{nothing:?}");
}

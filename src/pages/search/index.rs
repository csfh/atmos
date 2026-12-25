//! Every page and setting, with the words that each can be found by.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use super::synonyms::{ALSO, WITHIN};
use crate::hub::Hub;
use crate::pages::{Found, Item, of};

/// A page or a row, and what it can be found by.
pub(super) struct Place {
    pub(super) found: Found,
    pub(super) label: Vec<String>,
    pub(super) also: Vec<String>,
    /// What stands around it: its hint, its section and its buttons.
    pub(super) about: Vec<String>,
    /// The same without a section that is called by several things, such as "Lock, suspend, and shut down". Each
    /// of its settings is only one of them.
    pub(super) closely: Vec<String>,
    /// The name of its page, which narrows a search but finds nothing alone.
    pub(super) page: Vec<String>,
}

/// The words of a text as they are compared, and each two in a row as one: "Wi-Fi" is "wifi" too. Not what an
/// address begins with, or `com.mitchellh.ghostty` would be found by "commit", nor a "system drive" by "systemd",
/// the "time remaining" by "timer" and what is "past earlier" ones by "paste".
pub(super) fn words(text: &str) -> Vec<String> {
    let mut words = plain(text);
    let chance = |pair: &[String]| match pair[0].as_str() {
        "com" | "org" => true,
        "system" => pair[1].starts_with('d'),
        "time" => pair[1].starts_with('r'),
        "past" => pair[1].starts_with('e'),
        _ => false,
    };
    let pairs = words.windows(2).filter(|pair| !chance(pair));
    let pairs: Vec<_> = pairs.map(<[String]>::concat).collect();
    words.extend(pairs);
    words
}

pub(super) fn plain(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// A hint without what it tells of being used, which is the same for many: who looks for the password
/// doesn't look for all that ask for it, nor who looks for default apps for what the kernel's defaults are.
pub(super) fn what_it_is(hint: &str) -> String {
    let used =
        ["Asks for", "Asks you", "Opens in a terminal", "You will need", "Linux\u{a0}default", "Arch\u{a0}Linux"];
    let told = hint.split_inclusive(". ").filter(|sentence| !used.iter().any(|begins| sentence.starts_with(begins)));
    told.collect()
}

/// The description of a page without what would find it for something else. What is shown "over time" has nothing
/// to do with the time, and some of what is listed is a setting by itself, which comes before its page.
fn searched(hub: Hub) -> String {
    let about = hub.description();
    match hub {
        Hub::Appearance => about.replace("app icons, ", ""),
        Hub::Defaults => about.replace("browser, terminal, editor, and coding agent", "apps"),
        _ => about.replace("over time", ""),
    }
}

pub(super) static PLACES: LazyLock<Vec<Place>> = LazyLock::new(|| {
    let mut told = BTreeSet::new();
    let also = |key: &str| ALSO.iter().find(|(of, _)| *of == key).map_or(Vec::new(), |(_, also)| words(also));
    let mut places = Vec::new();
    for &hub in Hub::ALL {
        places.push(Place {
            found: Found { hub, key: None, label: hub.label(), section: "", thing: None },
            label: words(hub.label()),
            also: also(hub.slug()),
            about: [words(hub.group().label()), words(&searched(hub))].concat(),
            closely: Vec::new(),
            page: Vec::new(),
        });
        for section in of(hub) {
            let titled = words(section.title);
            let closely = if section.title.contains(" and ") { Vec::new() } else { titled.clone() };
            for item in section.items {
                let (label, hint) = match item {
                    Item::Set(_, label, hint) | Item::With(_, label, hint, _) => (*label, *hint),
                    Item::Run(run) => (run.label, run.hint),
                    Item::List(_) if !section.title.is_empty() => (section.title, ""),
                    Item::Chart(_, label) => (*label, "chart history"),
                    Item::Draw(drawing, _) => match drawing.chooses() {
                        Some((_, label, _)) => (label, ""),
                        None => continue,
                    },
                    _ => continue,
                };
                // A list under a setting of the same name is in the same place.
                if !told.insert((hub, label)) {
                    continue;
                }
                let mut own = words(&what_it_is(hint));
                // What its buttons do is found too.
                own.extend(item.runs().iter().flat_map(|run| words(run.label)));
                let key = match item {
                    // What is drawn has rows of its own.
                    Item::Draw(drawing, _) => drawing.chooses().map(|(.., place)| place.into()).unwrap_or_default(),
                    _ => item.key(),
                };
                places.push(Place {
                    label: words(label),
                    also: also(&key),
                    about: [&titled[..], &own].concat(),
                    closely: [&closely[..], &own].concat(),
                    page: words(hub.label()),
                    found: Found { hub, key: Some(key.clone()), label, section: section.title, thing: None },
                });
                let rows = WITHIN
                    .iter()
                    .filter(|(table, _)| matches!(item, Item::List(_)) && item.metrics().first() == Some(table));
                for &label in rows.flat_map(|(_, rows)| *rows) {
                    let key = format!("{key} {label}");
                    places.push(Place {
                        label: words(label),
                        also: also(&key),
                        about: titled.clone(),
                        closely: closely.clone(),
                        page: words(hub.label()),
                        found: Found { hub, key: Some(key), label, section: section.title, thing: None },
                    });
                }
            }
        }
    }
    places
});

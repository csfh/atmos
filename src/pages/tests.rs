//! What holds for all pages.

use std::collections::BTreeSet;

use super::*;
use crate::hub::Hub;
use crate::metrics::{Action, Metric, Value};

fn items() -> impl Iterator<Item = (Hub, &'static Item)> {
    Hub::ALL.iter().flat_map(|&hub| of(hub).iter().flat_map(move |s| s.items.iter().map(move |i| (hub, i))))
}

/// The ways to other pages are in one place on every page: together, and last.
#[test]
fn links_are_at_the_end() {
    for &hub in Hub::ALL {
        let sections = of(hub);
        for (i, section) in sections.iter().enumerate() {
            let links = section.items.iter().filter(|item| matches!(item, Item::Link(_))).count();
            let related = section.title == "Related";
            assert_eq!(links, if related { section.items.len() } else { 0 }, "{hub:?}, {}", section.title);
            assert!(!related || i + 1 == sections.len(), "{hub:?}: Related is not last");
        }
    }
}

/// Who follows a link finds one back on the other page, and links are in the order of the sidebar.
#[test]
fn links_go_both_ways() {
    let related = |hub| {
        let links = of(hub).iter().flat_map(|s| s.items);
        links.filter_map(|item| if let Item::Link(to) = item { Some(*to) } else { None }).collect::<Vec<_>>()
    };
    // Below hundreds of rows nobody would see them.
    let long = [Hub::Applications, Hub::Software, Hub::Changes];
    for &hub in Hub::ALL {
        let links = related(hub);
        assert!(links.is_sorted_by(|a, b| a < b), "{hub:?}: {links:?}");
        for to in links {
            assert!(long.contains(&to) || related(to).contains(&hub), "{to:?} doesn't link to {hub:?}");
        }
    }
}

/// The rows of a list come and go, and a button below them would go with them, or be far down.
#[test]
fn a_button_stands_above_its_list() {
    // For what isn't in the list, and for a list that is as long as there are displays.
    let below = [Action::NetworkWifiJoin, Action::DisplaysIdentify];
    for &hub in Hub::ALL {
        for section in of(hub) {
            let rows = section.items.iter().skip_while(|item| !matches!(item, Item::List(_)));
            let runs = rows.filter_map(|item| if let Item::Run(run) = item { Some(run) } else { None });
            let late: Vec<_> = runs.filter(|run| !below.contains(&run.action)).map(|run| run.label).collect();
            assert!(late.is_empty(), "{hub:?}, {}: {late:?}", section.title);
        }
    }
}

/// A button that is there while there is some of a thing needs atmosd to tell when there is none.
#[test]
fn a_button_goes_by_what_atmosd_tells() {
    for item in Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items) {
        let Item::With(metric, _, _, runs) = item else { continue };
        let asks = runs.iter().any(|(when, _)| matches!(when, While::With | While::Without));
        assert!(!asks || metric.without().is_some(), "{}", metric.name());
    }
}

/// What atmosd offers but no page has would be work for nobody.
#[test]
fn everything_atmosd_offers_is_on_a_page() {
    let shown: BTreeSet<_> = Hub::ALL.iter().flat_map(|&hub| metrics(hub)).collect();
    let missing: Vec<_> = Metric::ALL.iter().filter(|m| !shown.contains(m)).map(|m| m.name()).collect();
    assert!(missing.is_empty(), "on no page: {missing:?}");
}

#[test]
fn a_page_has_each_key_once() {
    for &hub in Hub::ALL {
        let mut seen = BTreeSet::new();
        for (_, item) in items().filter(|(of, _)| *of == hub) {
            assert!(seen.insert(item.key()), "{hub:?} has {} twice", item.key());
        }
        assert!(!seen.is_empty(), "{hub:?} is empty");
    }
}

#[test]
fn buttons_give_what_their_actions_take() {
    for (hub, item) in items() {
        for run in item.runs() {
            let place = format!("{hub:?} {}", run.label);
            let Some((arg, all, called)) = run.each else {
                check(&run.button(), &place);
                continue;
            };
            for value in all {
                named(&called(value), &place);
                let button = Button { does: Does::Run(run.call().with(arg, *value)), ..run.button() };
                check(&button, &place);
                assert_eq!(button.key(), run.button().key(), "{place}: its row won't tell how it went");
            }
        }
    }
}

/// Fails when a button leaves out an argument, or gives one its action doesn't take.
pub fn check(button: &Button, place: &str) {
    named(&button.label, place);
    for field in &button.fields {
        named(field.label, place);
    }
    if let Some(question) = &button.confirm {
        told(question, place);
        let title = button.title.as_ref().unwrap_or(&button.label);
        assert!(title.starts_with(&*button.label), "{place}: “{}” doesn't answer “{title}”", button.label);
    }
    let Does::Run(call) = &button.does else {
        return;
    };
    let mut given: Vec<_> = call.args.iter().map(|(name, _)| *name).collect();
    given.extend(button.fields.iter().map(|f| f.name));
    given.extend(button.asks.map(|_| "file"));
    let chosen = call.clone().with("file", "/data/a.png");
    assert!(button.asks.is_none() || chosen.key() == call.key(), "{place}: its row won't tell how it went");
    // The window adds it once it has the file.
    given.extend((call.action == Action::OmafileUse).then_some("check"));
    for (name, holds, needed) in call.action.takes() {
        assert!(!needed || given.contains(name), "{place}: {} needs {name}", call.action.name());
        if let Some((_, value)) = call.args.iter().find(|(had, _)| had == name) {
            assert_eq!(
                (value.is_string(), value.is_boolean()),
                (*holds == "text", *holds == "flag"),
                "{place}: {name}"
            );
        }
    }
    for name in given {
        assert!(call.action.takes().iter().any(|(takes, ..)| *takes == name), "{place}: takes no {name}");
    }
}

/// What holds for every text: one kind of quotes, one word for one thing.
fn written(text: &str, place: &str) {
    let first = text.trim_start_matches('`').chars().next();
    assert!(first.is_some_and(|c| c.is_uppercase() || c.is_numeric()), "{place}: “{text}” starts small");
    assert!(!text.contains('"'), "{place}: “{text}” has straight quotes");
    assert!(text.matches('`').count().is_multiple_of(2), "{place}: “{text}” leaves code open");
    assert!(!text.to_lowercase().contains("computer"), "{place}: “{text}” should say machine");
}

/// A label, a title, a button, or an empty state.
fn named(text: &str, place: &str) {
    written(text, place);
    assert!(!text.ends_with(['.', ':', '!']), "{place}: “{text}” is a name, not a sentence");
}

/// A hint, a note, or a question's text.
fn told(text: &str, place: &str) {
    written(text, place);
    assert!(text.ends_with('.'), "{place}: “{text}” has no full stop");
}

#[test]
fn texts_are_written_alike() {
    let row = |label: &str, hint: &str, place: &str| {
        named(label, place);
        if !hint.is_empty() {
            told(hint, place);
            assert_ne!(hint.trim_end_matches('.').to_lowercase(), label.to_lowercase(), "{place}: said twice");
        }
    };
    for &hub in Hub::ALL {
        named(hub.label(), hub.slug());
        told(hub.description(), hub.slug());
        for section in of(hub).iter().filter(|section| !section.title.is_empty()) {
            named(section.title, hub.slug());
            // It is read by itself, also in the search: what it is about is named, not pointed at.
            let vague = ["they", "them", "these", "it", "you", "yours", "here", "now", "everything"];
            let pointed = section.title.to_lowercase().split(' ').any(|word| vague.contains(&word));
            assert!(!pointed, "{}: “{}” says too little", hub.slug(), section.title);
        }
    }
    for (hub, item) in items() {
        let place = format!("{hub:?} {}", item.key());
        match item {
            Item::Set(_, label, hint) | Item::With(_, label, hint, _) => row(label, hint, &place),
            Item::Chart(_, label) => named(label, &place),
            Item::Note(text) => told(text, &place),
            Item::List(list) => {
                // Only the window's own shortcuts are never missing.
                if list.table().is_some() {
                    named(list.none, &place);
                }
                if let Some(find) = list.find {
                    named(&format!("Search {find}"), &place);
                }
            }
            Item::Run(_) | Item::Link(_) | Item::Draw(..) => {}
        }
        for run in item.runs() {
            row(run.label, run.hint, &place);
        }
    }
}

#[test]
fn a_button_is_found_in_the_row_it_is_in() {
    let place = place_of;
    let in_row = |name, row: &str| Some((name, row.to_string()));
    assert_eq!(place(Hub::Capture, "capture.stop"), in_row("Stop recording", "capture.recording"));
    assert_eq!(place(Hub::Profiles, "profiles.save"), in_row("Save the current settings", "profiles.save"));
    assert_eq!(place(Hub::Sound, "audio.volume"), in_row("Volume", "audio.volume"));
    assert_eq!(place(Hub::Sound, "capture.stop"), None);
    assert_eq!(setting("security.remove_key").to_string(), "Security: Remove the security key");
}

#[test]
fn values_are_written_for_people() {
    assert_eq!(write(Metric::IdleLock, &Value::Number(0.0)), "Never");
    assert_eq!(write(Metric::IdleLock, &Value::Number(300.0)), "5 min");
    assert_eq!(write(Metric::PowerProfile, &Value::Text("power-saver".into())), "Saver");
    assert_eq!(write(Metric::SystemChannel, &Value::Text("stable".into())), "Stable");
    assert_eq!(write(Metric::InputSensitivity, &Value::Number(-0.001)), "0.00");
    assert_eq!(write(Metric::WindowsInactiveOpacity, &Value::Number(0.95)), "95%");
    assert_eq!(logged(Metric::AudioMuted, "true"), Some(Value::Flag(true)));
    assert_eq!(logged(Metric::AudioVolume, "40"), Some(Value::Number(40.0)));
    assert_eq!(logged(Metric::AudioVolume, "loud"), None);
}

/// What tells how to use the switches of a section, or what they ask for, is read before them.
#[test]
fn how_to_use_a_section_is_told_first() {
    for hub in Hub::ALL {
        for section in of(*hub) {
            let late = section.items.iter().skip(1).find_map(|item| match item {
                Item::Note(text) if text.contains("The switch") || text.contains("your password, except") => Some(text),
                _ => None,
            });
            assert_eq!(late, None, "{}: {}", hub.label(), section.title);
        }
    }
}

/// What was changed, or couldn't be, leads to where it is set, not to a preview that is made of it.
#[test]
fn a_setting_is_at_home_where_it_is_set() {
    for &hub in Hub::ALL {
        for item in of(hub).iter().flat_map(|section| section.items) {
            if let Item::Set(metric, ..) = item
                && metric.writable()
            {
                let home = home_of(*metric).unwrap();
                assert_eq!((home.hub, home.key), (hub, Some(item.key())), "{}", metric.name());
            }
        }
    }
}

/// The log names the formats of the clock as the menu does, which has its names from atmosd.
#[test]
fn formats_of_the_clock_have_the_names_that_atmosd_gives_them() {
    let recorded = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let recorded: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(recorded).unwrap()).unwrap();
    for (metric, count) in [(Metric::BarClock, 10), (Metric::BarClockSide, 4)] {
        let options = recorded[metric.name()]["options"].as_array().unwrap();
        assert_eq!(options.len(), count);
        for option in options {
            assert_eq!(option_label(metric, option["value"].as_str().unwrap()), option["label"].as_str().unwrap());
        }
    }
    assert_eq!(option_label(Metric::BarClockSide, "HH\nmm\nss"), "HH mm ss");
}

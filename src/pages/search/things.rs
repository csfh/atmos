//! Finding what has a name of its own on this machine, such as a device or an app.

use std::rc::Rc;
use std::sync::LazyLock;

use super::index::{plain, words};
use super::matching::{Means, close, mistyped, within};
use super::query::is_aside;
use crate::hub::Hub;
use crate::metrics::{AppearanceThemesRow, Metric, Reading};
use crate::pages::chords::{Chord, only_keys};
use crate::pages::{
    Entry, Found, Look, Mark, SEARCHED, Thing, home_of, list_of, searched_with, sought_in, theme_place,
};
use crate::state::AppState;
use crate::theme::Palette;

/// The tables whose rows are found by name, on whatever page they are. Those of equal fit are listed in
/// this order.
pub const THINGS: [Metric; 14] = [
    Metric::AppsInstalled,
    Metric::AgentsInstalled,
    Metric::AppearanceThemes,
    Metric::BluetoothDevices,
    Metric::NetworkWifiNetworks,
    Metric::NetworkVpns,
    Metric::InputDevices,
    Metric::DisksMounted,
    Metric::DisksDrives,
    Metric::ProfilesSaved,
    Metric::AudioPrograms,
    Metric::ServicesUser,
    Metric::ServicesSystem,
    Metric::KeysShortcuts,
];

/// How many of them search lists.
const MOST_THINGS: usize = 8;

/// And how many shortcuts after those. Many are nearly the same, such as one for each workspace.
const MOST_SHORTCUTS: usize = 4;

/// And how many services, last of all. There are hundreds, and few are ever looked for.
const MOST_SERVICES: usize = 4;

/// All that a table has names for. `home` is where the page has it.
pub(super) fn named(s: &AppState, table: Metric, home: &Found) -> Vec<Thing> {
    if table == Metric::AppearanceThemes {
        let theme = |theme: AppearanceThemesRow| Thing {
            place: theme_place(&theme.slug),
            look: Look::Theme(Palette::of(&theme)),
            name: theme.name,
        };
        return s.metrics.table().into_iter().map(theme).collect();
    }
    let Some(list) = &home.key else { return Vec::new() };
    let thing = |entry: Entry| {
        let look = match entry.mark {
            Some(Mark::App(file)) if !file.is_empty() => Look::App(file),
            None if home.hub == Hub::Keybindings => Look::Keys(entry.keys.join(" or ")),
            _ => Look::Page,
        };
        Thing { place: format!("{list} {}", entry.key), name: entry.title, look }
    };
    list_of(home.hub, list).map_or(Vec::new(), |of| (of.rows)(s).into_iter().map(thing).collect())
}

/// What has a name of its own on this machine, and the words of that.
struct Named {
    pub(super) found: Found,
    own: Vec<String>,
    /// With each two in a row as one.
    all: Vec<String>,
}

/// All of them, and the readings they are made from. There are hundreds, and a search asks for them in every
/// frame.
pub struct Names {
    of: Vec<Option<Rc<Reading>>>,
    all: Vec<Named>,
}

/// The tables with the names, and what else is needed for their rows.
static TOLD_BY: LazyLock<Vec<Metric>> = LazyLock::new(|| {
    let mut all = THINGS.to_vec();
    for home in THINGS.into_iter().filter_map(home_of) {
        let list = home.key.as_ref().and_then(|key| list_of(home.hub, key));
        all.extend(list.map_or(&[][..], |list| list.metrics).iter().filter(|metric| !THINGS.contains(metric)));
    }
    all
});

/// The names, made again when one of the readings is another.
pub(super) fn names(s: &AppState) -> Rc<Names> {
    let same = |names: &&Rc<Names>| {
        names.of.iter().zip(&*TOLD_BY).all(|(had, &metric)| match (had, s.metrics.held(metric)) {
            (Some(had), Some(now)) => Rc::ptr_eq(had, now),
            (had, now) => had.is_none() && now.is_none(),
        })
    };
    if let Some(names) = s.search.names.borrow().as_ref().filter(same) {
        return names.clone();
    }
    let mut all = Vec::new();
    let homes = THINGS.into_iter().filter_map(|table| Some((table, home_of(table)?)));
    for (table, home) in homes.chain([(Metric::KeysShortcuts, Found::own_shortcuts())]) {
        all.extend(named(s, table, &home).into_iter().map(|thing| Named {
            own: plain(&thing.name),
            all: words(&thing.name),
            found: Found { thing: Some(thing), ..home.clone() },
        }));
    }
    let of = TOLD_BY.iter().map(|&metric| s.metrics.held(metric).cloned()).collect();
    let names = Rc::new(Names { of, all });
    *s.search.names.borrow_mut() = Some(names.clone());
    names
}

/// Finds what has a name of its own on this machine, such as a device or an app: every word of the
/// query begins a word of the name, or is within one. A single letter finds none.
pub fn things(s: &AppState, query: &str) -> Vec<Found> {
    let asked = plain(query);
    // A shortcut is found by its keys, too.
    if let Some(chord) = Chord::of(query) {
        let keys = |name: &Named| match &name.found.thing.as_ref()?.look {
            Look::Keys(all) => all.split(" or ").filter_map(|keys| chord.rank(keys)).min().filter(|rank| *rank < 2),
            _ => None,
        };
        let found = ranked(s, query, keys);
        if !found.is_empty() || only_keys(query).is_some() {
            return found;
        }
    }
    ranked(s, query, |name| {
        let all = |means: Means| asked.iter().all(|asked| name.all.iter().any(|word| means(asked, word)));
        let first = || name.all.first().is_some_and(|word| word.starts_with(&asked[0]));
        match () {
            () if all(|asked, word| word.starts_with(asked)) => Some(usize::from(!first())),
            () if all(within) => Some(2),
            () => None,
        }
    })
}

/// What people want to do with something that has a name: "uninstall firefox", "switch to tokyo night".
const DOING: &[&str] = &[
    "a",
    "an",
    "app",
    "apply",
    "change",
    "close",
    "connect",
    "delete",
    "disconnect",
    "edit",
    "eject",
    "end",
    "for",
    "forget",
    "from",
    "kill",
    "launch",
    "my",
    "of",
    "open",
    "pair",
    "quit",
    "remove",
    "restart",
    "run",
    "s",
    "set",
    "start",
    "stop",
    "switch",
    "the",
    "to",
    "uninstall",
    "unpair",
    "use",
];

/// What the things of a page are called, besides what the page is.
fn kind_of(hub: Hub) -> &'static str {
    match hub {
        Hub::Applications => "app program",
        Hub::Agentic => "agent",
        Hub::Appearance => "theme",
        Hub::Bluetooth | Hub::Input => "device",
        Hub::Network => "wi-fi vpn",
        Hub::Disks => "drive",
        Hub::Sound => "volume audio mute unmute",
        Hub::Keybindings => "shortcut",
        _ => "",
    }
}

/// Finds what is called by a query that also says what to do with it or what kind of thing it is, as in "remove night
/// profile". All other words must be of its name, and whole but for the last, which may still be typed: those of
/// services and shortcuts are common ones, and those of what plays are of apps, so these must be meant as well.
pub fn things_to_do(s: &AppState, query: &str) -> Vec<Found> {
    let asked = plain(query);
    let about: Vec<&String> = asked.iter().filter(|word| !DOING.contains(&word.as_str())).collect();
    let runs = asked.iter().any(|word| ["start", "stop", "restart"].contains(&word.as_str()));
    let last = asked.last();
    ranked(s, query, |name| {
        let home = words(&format!("{} {}", name.found.hub.label(), kind_of(name.found.hub)));
        let kind = |word: &String| word.chars().count() > 2 && home.iter().any(|of| of.starts_with(word.as_str()));
        let calls = |word: &String| name.all.iter().any(|of| of == word || Some(word) == last && of.starts_with(word));
        let (called, others): (Vec<&String>, Vec<_>) = about.iter().partition(|word| calls(word));
        let plays = name.found.hub == Hub::Sound;
        let common = plays || name.found.is_shortcut() || name.found.is_service() && !runs;
        let fits = called.iter().any(|word| word.chars().count() > 2) && others.iter().all(|word| kind(word));
        // Of "tokyo night" and "night", the first is what is called so.
        (fits && !(common && others.is_empty())).then_some(others.len())
    })
}

/// What is only done with a thing, and not with a setting.
const ONLY_THINGS: &[&str] = &["disconnect", "eject", "forget", "kill", "quit", "uninstall", "unpair"];

/// Whether a query is sure to be about this. It has its whole name, and either that is of several words, for "tokyo
/// night theme" is about that theme though there is a night light, too, or it is something to do with such things.
pub fn is_named(found: &Found, query: &str) -> bool {
    let asked = plain(query);
    let name = found.thing.as_ref().map(|thing| plain(&thing.name)).unwrap_or_default();
    let sure = name.len() > 1 || asked.iter().any(|word| ONLY_THINGS.contains(&word.as_str()));
    sure && !name.is_empty() && name.iter().all(|word| asked.contains(word))
}

/// Whether an app is meant before all of these pages and settings: it has the words of the query in its name, and
/// they have them only among what they are also called.
pub fn is_app_before(app: &Found, others: &[Found], query: &str) -> bool {
    let asked = plain(query);
    let name = app.thing.as_ref().map(|thing| plain(&thing.name)).unwrap_or_default();
    let says = |found: &Found| {
        let own = plain(found.name());
        asked.iter().any(|asked| own.iter().any(|word| word.starts_with(asked.as_str())))
    };
    let app = app.hub == Hub::Applications && !app.is_all();
    app && !asked.is_empty() && asked.iter().all(|word| name.contains(word)) && !others.iter().any(says)
}

/// Finds what has nearly that name, for a query that finds nothing: with a typo in it, or with more words
/// than the name has, as in "firefox browser".
pub fn things_like(s: &AppState, query: &str) -> Vec<Found> {
    let asked = plain(query);
    let found = ranked(s, query, |name| {
        let fits =
            |asked: &String| name.all.iter().any(|word| word.starts_with(asked.as_str()) || mistyped(asked, word));
        let telling = |word: &String| word.chars().count() >= 3 && !is_aside(word);
        match () {
            () if asked.iter().all(fits) => Some(0),
            () if name.own.iter().all(|word| asked.contains(word)) && name.own.iter().any(telling) => Some(1),
            () => None,
        }
    });
    if found.is_empty() { ranked(s, query, |name| close(&name.own, &asked).then_some(0)) } else { found }
}

fn ranked(s: &AppState, query: &str, rank: impl Fn(&Named) -> Option<usize>) -> Vec<Found> {
    if query.trim().chars().count() < 2 || plain(query).is_empty() {
        return Vec::new();
    }
    let names = names(s);
    let fits = |name: &Named| Some((rank(name)?, name.found.clone()));
    let mut found: Vec<_> = names.all.iter().filter_map(fits).collect();
    found.sort_by_key(|(rank, _)| *rank);
    let (keys, others): (Vec<_>, Vec<_>) = found.into_iter().map(|(_, found)| found).partition(Found::is_shortcut);
    let (services, things): (Vec<_>, Vec<_>) = others.into_iter().partition(Found::is_service);
    let groups = [(things, MOST_THINGS), (keys, MOST_SHORTCUTS), (services, MOST_SERVICES)];
    groups.into_iter().flat_map(|(group, most)| shortened(s, query, group, most)).collect()
}

/// The best of what was found, and after them a way to the rest in each list that has more. It takes the room of one,
/// so where only one is left that is there itself.
fn shortened(s: &AppState, query: &str, mut best: Vec<Found>, most: usize) -> Vec<Found> {
    let rest = best.split_off(most.min(best.len()));
    // A list without a search of its own is looked through by that of another one.
    let home = |found: &Found| {
        let own = found.key.clone()?;
        let other = list_of(found.hub, &own).and_then(|list| list.along);
        Some(other.map_or(own, Into::into))
    };
    // The first that is left of each list, and how many there are.
    let mut cut: Vec<(Found, usize)> = Vec::new();
    for found in rest {
        match cut.iter_mut().find(|(other, _)| home(other) == home(&found)) {
            Some((_, left)) => *left += 1,
            None => cut.push((found, 1)),
        }
    }
    let ways = cut.into_iter().filter_map(|(last, left)| {
        let key = home(&last)?;
        let found = Found { key: Some(key.clone()), ..last.clone() };
        let all = list_of(found.hub, &key).filter(|list| list.find.is_some())?.entries(s);
        if all.len() <= SEARCHED {
            return None;
        }
        let with = searched_with(found.hub, &key).map(|other| other.entries(s)).unwrap_or_default();
        let every: Vec<&Entry> = all.iter().chain(&*with).collect();
        // Its search looks at more than the names, so it is asked how many it has.
        let count = sought_in(&every, &query.trim().to_lowercase()).len();
        let listed = best.iter().filter(|other| home(other) == found.key).count();
        let thing = Thing { place: format!("{key} show all"), name: format!("Show all {count}"), look: Look::All };
        match count.checked_sub(listed)? {
            0 => None,
            1 if left == 1 => Some(last),
            _ => Some(Found { thing: Some(thing), ..found }),
        }
    });
    let ways: Vec<_> = ways.collect();
    best.extend(ways);
    best
}

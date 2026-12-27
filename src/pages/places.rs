//! Where something is: a page, a row on it, or a thing in a list.

use super::{Item, List, Section, metrics, of};
use crate::hub::Hub;
use crate::metrics::Metric;
use crate::state::safe;
use crate::theme::Palette;

/// A page or a setting that search found.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub hub: Hub,
    /// The setting's place on the page. None is the page itself.
    pub key: Option<String>,
    pub label: &'static str,
    /// The title of its section, if it has one.
    pub section: &'static str,
    /// What it is in the list with that key, when it isn't all of the list.
    pub thing: Option<Thing>,
}

impl Found {
    /// What has to be read before it is there. For what is drawn that is all of the page.
    pub fn metrics(&self) -> Vec<Metric> {
        let mut items = of(self.hub).iter().flat_map(|section| section.items);
        // A row within a list has the key of the list and its own name.
        let within = |list: &str, key: &str| key.strip_prefix(list).is_some_and(|row| row.starts_with(' '));
        let of = |item: &Item, key: &str| item.key() == key || !item.key().is_empty() && within(&item.key(), key);
        let item = items.find(|item| self.key.as_ref().is_some_and(|key| of(item, key)));
        item.map_or_else(|| metrics(self.hub), |item| item.metrics().to_vec())
    }
}

/// What stands below the name of what has this key on a page, or nothing.
pub fn hint_of(hub: Hub, key: &str) -> &'static str {
    let item = of(hub).iter().flat_map(|section| section.items).find(|item| item.key() == key);
    match item {
        Some(Item::Set(_, _, hint) | Item::With(_, _, hint, _)) => hint,
        Some(Item::Run(run)) => run.hint,
        _ => "",
    }
}

/// Something of this machine that has a name, such as a device or an app.
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    /// The key of its row or card on the page.
    pub place: String,
    pub name: String,
    pub look: Look,
}

/// What a thing is known by beside its name.
#[derive(Clone, PartialEq, Debug)]
pub enum Look {
    /// The icon of its page.
    Page,
    /// An app, by the file with its icon.
    App(String),
    /// A theme, by its colors.
    Theme(Palette),
    /// What a shortcut does, by its keys.
    Keys(String),
    /// Not one thing, but all in its list that search finds there.
    All,
}

/// What the setting or button with this key is called on its page, and the key of the row it is
/// in. None for what is in a list.
pub fn place_of(hub: Hub, key: &str) -> Option<(&'static str, String)> {
    of(hub).iter().flat_map(|section| section.items).find_map(|item| match item {
        Item::Set(metric, label, _) | Item::With(metric, label, ..) if metric.name() == key => {
            Some((*label, item.key()))
        }
        Item::Draw(drawing, _) => {
            let (_, label, place) = drawing.chooses().filter(|(metric, ..)| metric.name() == key)?;
            Some((label, place.into()))
        }
        _ => item.runs().into_iter().find(|run| run.call().key() == key).map(|run| (run.label, item.key())),
    })
}

/// The key of a theme's card.
pub fn theme_place(slug: &str) -> String {
    format!("theme-{slug}")
}

/// The list with this key on a page.
pub fn list_of(hub: Hub, key: &str) -> Option<&'static List> {
    of(hub).iter().flat_map(|section| section.items).find_map(|item| match item {
        Item::List(list) if item.key() == key => Some(list),
        _ => None,
    })
}

/// The list that is searched together with the one that has this key.
pub fn searched_with(hub: Hub, key: &str) -> Option<&'static List> {
    if let Some(other) = list_of(hub, key)?.along {
        return list_of(hub, other);
    }
    of(hub).iter().flat_map(|section| section.items).find_map(|item| match item {
        Item::List(list) if list.along == Some(key) => Some(list),
        _ => None,
    })
}

/// Where a metric is at home: not on a page that sums up others, unless it is only there. Where it has a row
/// of its own comes before a drawing that is made of it, such as the preview of the desktop.
pub fn home_of(metric: Metric) -> Option<Found> {
    let sums_up = [Hub::Home, Hub::Sentinel, Hub::Favorites, Hub::Monitor, Hub::Diagnostics];
    let pages = Hub::ALL.iter().filter(|hub| !sums_up.contains(hub)).chain([&Hub::Monitor]);
    let is_own = |item: &&Item| match item {
        Item::Draw(drawing, _) => drawing.chooses().is_some_and(|(chosen, ..)| chosen == metric),
        // It may only take its names from another.
        Item::List(list) => list.table() == Some(metric),
        _ => true,
    };
    let find = |fits: &dyn Fn(&&Item) -> bool| {
        pages.clone().copied().find_map(|hub| {
            of(hub).iter().find_map(|section| {
                let item = section.items.iter().find(|item| item.metrics().contains(&metric) && fits(item))?;
                let key = match item {
                    // What is drawn has places of its own.
                    Item::Draw(drawing, _) => drawing.chooses().map_or(item.key(), |(.., place)| place.into()),
                    _ => item.key(),
                };
                Some(Found { hub, key: Some(key), label: hub.label(), section: section.title, thing: None })
            })
        })
    };
    find(&is_own).or_else(|| find(&|_| true))
}

/// Whether what has this key on a page is a single row: one of a list or a setting, not a list as a whole
/// or a drawing, which may be higher than the window.
pub fn is_row(hub: Hub, key: &str) -> bool {
    of(hub).iter().flat_map(|section| section.items).all(|item| match item {
        Item::Draw(drawing, _) => item.key() != key && drawing.chooses().is_none_or(|(.., place)| place != key),
        Item::List(_) => item.key() != key,
        _ => true,
    })
}

impl Found {
    /// The name of the metric or the action that it is about. The key of a list or a chart says first that it is one,
    /// and that of a row within a list says last which.
    pub fn about(&self) -> Option<&str> {
        let key = self.key.as_deref()?;
        let named = ["list ", "chart "].iter().find_map(|kind| key.strip_prefix(kind)).unwrap_or(key);
        let own = named.split(' ').next()?;
        // What is chosen in a drawing has a place with a name of its own.
        let drawn = of(self.hub).iter().flat_map(|section| section.items).find_map(|item| match item {
            Item::Draw(drawing, _) => drawing.chooses().filter(|(.., place)| *place == own),
            _ => None,
        });
        Some(drawn.map_or(own, |(metric, ..)| metric.name()))
    }

    /// A page itself.
    pub fn page(hub: Hub) -> Found {
        Found { hub, key: None, label: hub.label(), section: "", thing: None }
    }

    /// What has this key on a page.
    pub fn on(hub: Hub, key: String) -> Found {
        Found { key: Some(key), ..Found::page(hub) }
    }

    /// The shortcuts that work in this window.
    pub fn own_shortcuts() -> Found {
        Found { label: "Atmos shortcuts", ..Found::on(Hub::Keybindings, "list own".into()) }
    }

    /// Whether it is a service by its name, not the page or a setting.
    pub fn is_service(&self) -> bool {
        self.hub == Hub::Services && self.thing.is_some()
    }

    pub fn is_shortcut(&self) -> bool {
        self.hub == Hub::Keybindings && self.thing.is_some()
    }

    /// Whether it leads to all that its list has, not to one thing.
    pub fn is_all(&self) -> bool {
        self.thing.as_ref().is_some_and(|thing| thing.look == Look::All)
    }

    /// What it is called.
    pub fn name(&self) -> &str {
        self.thing.as_ref().map_or(self.label, |thing| &thing.name)
    }

    /// The key of what is found on its page: the row, or for a list the section it fills.
    pub fn place(&self) -> Option<String> {
        let key = self.key.as_ref()?;
        if let Some(thing) = &self.thing {
            return Some(thing.place.clone());
        }
        let lists = |s: &Section| s.items.iter().any(|i| matches!(i, Item::List(_)) && i.key() == *key);
        Some(of(self.hub).iter().position(lists).map_or(key.clone(), |i| format!("section-{i}")))
    }

    /// The key of its row in the sidebar.
    pub fn row(&self) -> String {
        match &self.key {
            None => format!("nav-{}", self.hub.slug()),
            Some(key) => {
                let place = self.thing.as_ref().map_or(key, |thing| &thing.place);
                format!("found-{}-{}", self.hub.slug(), safe(place))
            }
        }
    }
}

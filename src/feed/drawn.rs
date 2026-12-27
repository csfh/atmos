//! What the drawings of a page show.

use std::collections::BTreeMap;

use atmos_protocol::view::{Busy, Device, Gallery, Ground, InMemory, Pick, Screen, Swatches, Tile, Vital, Wellness};
use serde::de::DeserializeOwned;
use serde_json::Value as Json;

#[derive(Default)]
pub enum Drawn {
    /// It has nothing to show, or nothing that this window knows how to draw.
    #[default]
    Nothing,
    /// The most important readings, on the page of all others or on their own.
    Vitals(Vec<Vital>),
    Wellness(Wellness),
    Quick(Vec<Tile>),
    /// The favorite pages, which the window has anyway.
    Favorites,
    Threads(Busy),
    Memory(InMemory),
    /// The desktop in small, and whether its bar and its dock matter.
    Desktop(Screen),
    Themes(Gallery),
    Wallpapers(Gallery),
    IconSets(Gallery),
    Accents(Swatches),
    Machine(Device),
    Arrangement(Ground),
    /// How far back the charts go.
    Span(Pick),
    /// What the lines of a chart are at now, by their names.
    Now(BTreeMap<String, String>),
}

impl Drawn {
    /// The keys of the settings that are chosen in it.
    pub fn keys(&self) -> Vec<&str> {
        match self {
            Drawn::Quick(tiles) => tiles.iter().map(|tile| tile.setting.as_str()).collect(),
            Drawn::Themes(all) | Drawn::Wallpapers(all) | Drawn::IconSets(all) => vec![&all.setting],
            Drawn::Accents(all) => vec![&all.setting],
            Drawn::Span(pick) => vec![&pick.does.key],
            _ => Vec::new(),
        }
    }

    /// What atmosd says that a drawing of this name shows.
    pub(super) fn read(name: &str, of: Json) -> Drawn {
        fn all<T: DeserializeOwned>(of: Json, drawn: fn(T) -> Drawn) -> Drawn {
            serde_json::from_value(of).map_or(Drawn::Nothing, drawn)
        }
        match name {
            "" if of.is_object() => all(of, Drawn::Now),
            "overview" | "vitals" => all(of, Drawn::Vitals),
            "wellness" => all(of, Drawn::Wellness),
            "quick" => all(of, Drawn::Quick),
            "favorites" => Drawn::Favorites,
            "threads" => all(of, Drawn::Threads),
            "memory" => all(of, Drawn::Memory),
            "windows" | "desktop" => all(of, Drawn::Desktop),
            "themes" => all(of, Drawn::Themes),
            "wallpapers" => all(of, Drawn::Wallpapers),
            "icon-sets" => all(of, Drawn::IconSets),
            "accents" => all(of, Drawn::Accents),
            "machine" => all(of, Drawn::Machine),
            "arrangement" => all(of, Drawn::Arrangement),
            "span" => all(of, Drawn::Span),
            _ => Drawn::Nothing,
        }
    }
}

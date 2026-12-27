//! The controls that devices have, such as the zoom of a webcam. Only the device knows which there are and how far
//! they go, so atmosd lists them, all in the same way, with one action that sets them.

use std::rc::Rc;

use serde::Deserialize;

use super::head;
use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, Offered};
use crate::pages::{Entry, Pick, Slide};
use crate::phrases::raised;
use crate::state::{AppState, Lever, Own};

/// A row of any of their tables.
#[derive(Deserialize)]
struct Control {
    id: String,
    device: String,
    title: String,
    label: String,
    #[serde(default)]
    about: String,
    kind: String,
    value: String,
    #[serde(default)]
    options: String,
    #[serde(default)]
    low: f64,
    #[serde(default)]
    high: f64,
    #[serde(default)]
    step: f64,
    #[serde(default)]
    unit: String,
    locked: Option<String>,
}

/// Their tables, what sets one of each, and the page it is on.
const TABLES: [(Metric, Action, Hub); 8] = [
    (Metric::AudioCards, Action::AudioSetCard, Hub::Sound),
    (Metric::CameraControls, Action::CameraSet, Hub::Camera),
    (Metric::DisplaysControls, Action::DisplaysSetControl, Hub::Displays),
    (Metric::FilmDisplays, Action::FilmSetDisplay, Hub::Film),
    (Metric::GraphicsControls, Action::GraphicsSet, Hub::Graphics),
    (Metric::HardwareThunderbolt, Action::HardwareSetThunderbolt, Hub::Hardware),
    (Metric::HardwareUsb, Action::HardwareSetUsb, Hub::Hardware),
    (Metric::NetworkControls, Action::NetworkSetControl, Hub::Network),
];

/// The page of the controls that an action sets, and the table they are in.
pub fn controls_of(action: Action) -> Option<(Hub, Metric)> {
    TABLES.iter().find(|(_, set, _)| *set == action).map(|(table, _, hub)| (*hub, *table))
}

fn controls(s: &AppState, table: Metric) -> Vec<Entry> {
    let Some((_, set, _)) = TABLES.iter().find(|(of, ..)| *of == table).copied() else { return Vec::new() };
    let read = |row: &serde_json::Value| Control::deserialize(row).ok();
    let all: Vec<Control> = s.metrics.get(table).rows.iter().filter_map(read).collect();
    let mut rows: Vec<Entry> = all.iter().map(|c| c.entry(table, set)).collect();
    let mut groups: Vec<(usize, &str, &str)> = Vec::new();
    for (i, c) in all.iter().enumerate() {
        if groups.last().is_none_or(|(_, device, _)| *device != c.device) {
            groups.push((i, &c.device, &c.title));
        }
    }
    // With a single control for each device, the name of that is all there is to tell.
    if groups.len() == rows.len() && rows.len() > 1 {
        for (row, c) in rows.iter_mut().zip(&all) {
            (row.title, row.apart) = (c.title.clone(), String::new());
        }
        return rows;
    }
    head(&mut rows, &groups);
    rows
}

impl Control {
    fn options(&self) -> Vec<Offered> {
        let option = |line: &str| line.split_once('\t').map(|(value, label)| Offered::new(value, label));
        self.options.lines().filter_map(option).collect()
    }

    /// Its value in words.
    fn shown(&self) -> String {
        match &*self.kind {
            "choice" => {
                let now = self.options().into_iter().find(|o| o.value == self.value);
                now.map_or_else(|| self.value.clone(), |o| o.label)
            }
            "level" => format!("{}{}", self.value, self.unit),
            _ => raised(&self.value),
        }
    }

    fn entry(&self, table: Metric, set: Action) -> Entry {
        let call = Call::new(set).with("id", &*self.id);
        let entry = Entry::new(&*self.id, &*self.label).apart(&*self.title);
        if let Some(first) = &self.locked {
            return entry.explained(format!("{}.", first.trim_end_matches('.'))).value(self.shown());
        }
        let entry = entry.explained(&*self.about);
        match &*self.kind {
            "choice" => entry.pick(Pick {
                label: "",
                now: self.value.clone(),
                options: self.options(),
                choose: Rc::new(move |value| call.clone().with("to", value)),
            }),
            "level" => {
                let own = Own {
                    range: (self.low, self.high, self.step),
                    unit: self.unit.clone(),
                    name: format!("{} of {}", self.label, self.title),
                    set,
                };
                let lever = Lever { own: Some(Rc::new(own)), ..Lever::of(table, &self.id) };
                let slide = Slide { label: "", lever, value: self.value.parse().ok(), none: "", mute: None };
                Entry { slide: Some(slide), ..entry }
            }
            _ => {
                let on = self.value == "on";
                entry.switch("", on, call.with("to", if on { "off" } else { "on" }))
            }
        }
    }
}

macro_rules! lists {
    ($($name:ident $table:ident)*) => {
        $(pub fn $name(s: &AppState) -> Vec<Entry> {
            controls(s, Metric::$table)
        })*
    };
}

lists! {
    sound_cards AudioCards
    webcams CameraControls
    display_controls DisplaysControls
    film_displays FilmDisplays
    graphics_controls GraphicsControls
    thunderbolt HardwareThunderbolt
    usb HardwareUsb
    connections NetworkControls
}

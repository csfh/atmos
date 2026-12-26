//! The controls that devices have, such as the zoom of a webcam. Only the device knows which there are and how far
//! they go, so atmosd lists them, all in the same way, with one action that sets them.

use std::rc::Rc;

use serde::Deserialize;

use super::head;
use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, Offered};
use crate::pages::{Entry, Pick, Slide, capital};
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
    trial: bool,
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

/// What the log says of one: `Logitech BRIO, zoom: 100% → 150%`, as the control, its device, and the change.
pub(super) fn told_of_control(text: &str) -> Option<(String, &str, &str)> {
    let (of, change) = text.rsplit_once(": ")?;
    let (device, control) = of.rsplit_once(", ")?;
    Some((capital(control), device, change))
}

/// A control that was changed: what it was before the first change, and what the last one made it, both as the log
/// has it. `back` is what its action takes to set it back, as JSON.
#[derive(Deserialize)]
pub struct ControlChanged {
    name: String,
    of: String,
    was: String,
    now: String,
    #[serde(default)]
    back: String,
}

impl ControlChanged {
    pub fn action(&self) -> Option<Action> {
        Action::from_name(&self.name).filter(|action| controls_of(*action).is_some())
    }

    /// The id of the control, and the value that it had.
    pub fn args(&self) -> Option<(String, String)> {
        #[derive(Deserialize)]
        struct Args {
            id: String,
            to: String,
        }
        serde_json::from_str::<Args>(&self.back).ok().map(|args| (args.id, args.to))
    }

    /// What sets it back if it still is as it was made, with what to say of that and whether it is on trial then.
    /// Or why it can't be set back. `rows` are those of its table.
    pub fn back(&self, rows: &[serde_json::Value]) -> Option<Result<(String, Call, bool), String>> {
        let (action, (id, to)) = (self.action()?, self.args()?);
        let what = match self.of.rsplit_once(", ") {
            Some((device, control)) => format!("the {control} of {device}"),
            None => self.of.clone(),
        };
        let row = rows.iter().find(|row| row["id"] == *id).and_then(|row| Control::deserialize(row).ok());
        let Some(control) = row else {
            return Some(Err(format!("{} is not there, so it can't be set back to {}.", capital(&what), self.was)));
        };
        if !control.is_near(&self.now) || control.value == to || self.was == self.now {
            return None;
        }
        if let Some(first) = &control.locked {
            return Some(Err(format!("{} can't be set back to {}: {first}.", capital(&what), self.was)));
        }
        let call = Call::new(action).with("id", id).with("to", to);
        Some(Ok((format!("set {what} back from {} to {}", control.shown(), self.was), call, control.trial)))
    }
}

fn controls(s: &AppState, table: Metric) -> Vec<Entry> {
    let Some((_, set, hub)) = TABLES.iter().find(|(of, ..)| *of == table).copied() else { return Vec::new() };
    let read = |row: &serde_json::Value| Control::deserialize(row).ok();
    let all: Vec<Control> = s.metrics.get(table).rows.iter().filter_map(read).collect();
    let mut rows: Vec<Entry> = all.iter().map(|c| c.entry(table, set, hub)).collect();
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

    /// Its value, as the log has it.
    fn shown(&self) -> String {
        match &*self.kind {
            "choice" => {
                let now = self.options().into_iter().find(|o| o.value == self.value);
                now.map_or_else(|| self.value.clone(), |o| o.label)
            }
            "level" => format!("{}{}", self.value, self.unit),
            _ => capital(&self.value),
        }
    }

    /// Whether it is at a value that the log has. A device may round what it is given.
    fn is_near(&self, logged: &str) -> bool {
        let number = |text: &str| text.strip_suffix(&*self.unit).and_then(|v| v.parse::<f64>().ok());
        match (&*self.kind, number(&self.shown()), number(logged)) {
            ("level", Some(now), Some(then)) => (now - then).abs() <= self.step,
            _ => self.shown() == logged,
        }
    }

    fn entry(&self, table: Metric, set: Action, hub: Hub) -> Entry {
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
                // What is on trial has a way back of its own.
                goes_back: !self.trial,
            }),
            "level" => {
                let own = Own {
                    range: (self.low, self.high, self.step),
                    unit: self.unit.clone(),
                    name: format!("{} of {}", self.label, self.title),
                    set,
                    hub,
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

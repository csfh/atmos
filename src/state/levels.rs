//! Levels: sliders, and what they are being moved to.

use std::rc::Rc;

use super::AppState;
use rune::TextEdit;

use super::dialogs::{Dialog, Field, Overlay, Step, Target};
use crate::hub::Hub;
use crate::metrics::{Action, AudioProgramsRow, Call, DisplaysConnectedRow, DisplaysLightRow, End, Metric, To, Value};
use crate::pages;
use crate::scale::{self, Scale};
use crate::ui::kit::safe;

/// What a slider moves: a level of the machine, or that of one of its displays or programs.
#[derive(Clone, PartialEq, Debug)]
pub struct Lever {
    /// What it is, and how far it goes.
    pub metric: Metric,
    /// The display, or the program for the volume. Nothing if it is that of the machine.
    pub item: Rc<str>,
}

impl Lever {
    pub fn of(metric: Metric, item: &str) -> Lever {
        Lever { metric, item: item.into() }
    }

    /// The key of its slider.
    pub fn key(&self) -> String {
        match &*self.item {
            "" => format!("{}-slider", self.metric.name()),
            item => safe(&format!("{} {item}-slider", self.metric.name())),
        }
    }

    fn is_sound(&self) -> bool {
        self.metric == Metric::AudioVolume
    }

    /// What sets it for one display or program.
    pub fn call(&self, to: f64) -> Call {
        match self.is_sound() {
            true => Call::new(Action::AudioSetProgramVolume).with("program", &*self.item).with("volume", to),
            false => Call::new(Action::DisplaysSetBrightness).with("display", &*self.item).with("brightness", to),
        }
    }

    /// The table that says where it is for one display or program, and the column there.
    pub fn told_in(&self) -> (Metric, &'static str) {
        match self.is_sound() {
            true => (Metric::AudioPrograms, "volume"),
            false => (Metric::DisplaysLight, "brightness"),
        }
    }

    /// The page it is on, and what it is of `name`.
    pub fn called(&self, name: &str) -> (Hub, String) {
        match self.is_sound() {
            true => (Hub::Sound, format!("Volume of {name}")),
            false => (Hub::Displays, format!("Brightness of {name}")),
        }
    }
}

impl From<Metric> for Lever {
    fn from(metric: Metric) -> Lever {
        Lever::of(metric, "")
    }
}

/// A slider that keys move, and where to.
#[derive(Clone, PartialEq, Debug)]
pub struct Nudged {
    pub lever: Lever,
    pub to: f64,
    /// Whether that is set already.
    pub set: bool,
    /// When the keys count as done, on Rune's clock. The next frame sets that.
    pub until: Option<f64>,
}

/// A setting whose choices are gone through, as with an arrow key that is held.
#[derive(Clone, PartialEq, Debug)]
pub struct Picked {
    pub metric: Metric,
    /// The change that the first of them was, for the way back.
    pub first: Option<u32>,
    /// When that counts as done, on Rune's clock. The next frame sets that.
    pub until: Option<f64>,
}

impl AppState {
    /// Chooses one of a few for a setting. As with [`AppState::nudge`] the first is set at once, and of
    /// those that follow it closely only the last.
    pub fn pick(&mut self, metric: Metric, value: &str) {
        if self.metrics.text(metric) == Some(value) {
            return;
        }
        let value = Value::Text(value.into());
        if let Some(picked) = self.picked.as_mut().filter(|picked| picked.metric == metric) {
            picked.until = None;
            self.metrics.ahead = Some((metric, value));
            return;
        }
        self.settle_nudge();
        self.metrics.set(metric, value);
        self.picked = Some(Picked { metric, first: self.metrics.last_made(), until: None });
    }

    /// Moves a slider by a key. The first step is set at once. Those that follow it closely, as from
    /// a key that is held down, are set together when they end: each can take the machine a moment.
    pub fn nudge(&mut self, lever: &Lever, to: f64) {
        match &mut self.nudged {
            Some(nudged) if nudged.lever == *lever => {
                (nudged.set, nudged.to, nudged.until) = (nudged.set && nudged.to == to, to, None);
            }
            _ => {
                self.settle_nudge();
                self.set_level(lever, to);
                self.nudged = Some(Nudged { lever: lever.clone(), to, set: true, until: None });
            }
        }
    }

    /// Where a slider is when nobody moves it.
    pub fn level(&self, lever: &Lever) -> Option<f64> {
        if lever.item.is_empty() {
            return self.metrics.number(lever.metric);
        }
        if lever.is_sound() {
            let all = self.metrics.table::<AudioProgramsRow>();
            return all.into_iter().find(|r| r.name == *lever.item).map(|r| r.volume);
        }
        self.metrics.table::<DisplaysLightRow>().into_iter().find(|r| r.name == *lever.item).map(|r| r.brightness)
    }

    pub fn set_level(&mut self, lever: &Lever, to: f64) {
        if lever.item.is_empty() {
            return self.metrics.set(lever.metric, Value::Number(to));
        }
        let was = self.level(lever).filter(|was| *was != to);
        self.metrics.run(&lever.call(to));
        if let Some(was) = was {
            let all = self.metrics.table::<DisplaysConnectedRow>();
            let of = all.iter().find(|display| display.name == *lever.item);
            let of = of.map_or(lever.item.to_string(), |display| pages::display_name(display, &all));
            let end = |to: f64| End { to: To::Level(lever.clone(), to), name: Some(of.clone()) };
            self.metrics.note(&lever.call(to).key(), end(was), end(to));
        }
        // It shows there at once. atmosd reads it again when it is done, however that went.
        let (table, column) = lever.told_in();
        self.metrics.suppose(table, &lever.item, column, to);
    }

    /// Sets what the keys left to be set.
    pub fn settle_nudge(&mut self) {
        if let Some(picked) = self.picked.take()
            && let Some((metric, value)) = self.metrics.ahead.take()
            && self.metrics.value(metric) != Some(&value)
        {
            self.metrics.set(metric, value);
            self.metrics.join(picked.first);
        }
        if let Some(Nudged { lever, to, set: false, .. }) = self.nudged.take() {
            self.set_level(&lever, to);
        }
    }

    /// Where a slider is while it is moved, before that is set.
    pub fn moved(&self, lever: &Lever) -> Option<f64> {
        let nudged = self.nudged.as_ref().map(|n| (&n.lever, n.to));
        let dragged = self.drag.as_ref().map(|(of, to)| (of, *to));
        dragged.or(nudged).filter(|(of, _)| *of == lever).map(|(_, to)| to)
    }

    /// Asks for the value of a slider, for one that is hard to hit or between its stops.
    pub fn ask_value(&mut self, lever: &Lever, label: &str) {
        self.settle_nudge();
        self.note_focus(Some(&lever.key()));
        let usual = usual(lever.metric).map_or(String::new(), |usual| format!(" The default is {usual}."));
        self.ask(Dialog {
            title: label.into(),
            body: format!("{}.{usual}", scale::range(lever.metric)),
            fields: vec![Field::titled("value")],
            button: "Set".into(),
            danger: false,
            target: match lever.item.is_empty() {
                true => Target::Set(lever.metric),
                false => Target::Level(lever.clone()),
            },
            step: Step::Asking,
        });
    }

    /// Sets the level that is being typed to what it is unless somebody changes it.
    pub fn accept_usual(&mut self) {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return };
        let (Some(lever), [field]) = (dialog.target.lever(), &dialog.fields[..]) else { return };
        let Some(usual) = usual(lever.metric) else { return };
        let key = field.key();
        *self.field(&key) = TextEdit::new(usual);
        self.accept();
    }
}

/// What a level is unless somebody changes it, where that is known, as its page writes it.
pub fn usual(metric: Metric) -> Option<String> {
    Some(pages::write(metric, &Value::Number(Scale::of(metric).usual?)))
}

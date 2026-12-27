//! What was read of a metric, and how much it can be trusted.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::call::Step;
use super::value::Value;

/// How much a reading can be trusted. atmosd never sends a value it did not read.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ok,
    /// Nothing has been read yet.
    #[default]
    Pending,
    /// The values are the last good ones; reading them has failed since.
    Stale,
    /// This machine doesn't have it.
    Unavailable,
    /// atmosd isn't allowed to read it.
    Denied,
    Failed,
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
pub struct Reading {
    pub state: State,
    /// Why the state isn't `Ok`.
    pub reason: Option<String>,
    /// The thing that isn't there, such as "battery", where that is all there is to it.
    pub lacks: Option<String>,
    /// What would help, if anything does.
    pub mend: Option<Step>,
    /// When it was read, in Unix milliseconds. 0 when it never was.
    #[serde(default)]
    pub at: i64,
    /// By item, such as a thread number. A metric with one value has the key `""`.
    #[serde(default)]
    pub values: BTreeMap<String, Value>,
    /// A table's rows; see [`Feed::table`].
    #[serde(default)]
    pub rows: Vec<Json>,
    /// What a choice offers on this machine.
    #[serde(default)]
    pub options: Vec<Offered>,
}

/// Why a machine doesn't have something, as its [`Reading`] says it.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Absence {
    pub reason: String,
    pub lacks: Option<String>,
    pub mend: Option<Step>,
}

impl Absence {
    pub fn of(thing: &str) -> Absence {
        Absence { reason: format!("no {thing}"), lacks: Some(thing.into()), mend: None }
    }
}

impl From<Absence> for Reading {
    fn from(why: Absence) -> Reading {
        let Absence { reason, lacks, mend } = why;
        Reading { state: State::Unavailable, reason: Some(reason), lacks, mend, ..Reading::default() }
    }
}

/// One option of a choice, and what to call it.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct Offered {
    pub value: String,
    pub label: String,
    /// The file of its icon, if it has one.
    #[serde(default)]
    pub icon: String,
    /// Other names of it, which a search finds it by.
    #[serde(default)]
    pub also: Vec<String>,
    /// What tells more of it, below its label.
    #[serde(default)]
    pub about: String,
}

impl Offered {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Offered {
        Offered {
            value: value.into(),
            label: label.into(),
            icon: String::new(),
            also: Vec::new(),
            about: String::new(),
        }
    }
}

impl Reading {
    /// Why it isn't there, if atmosd says that it isn't.
    pub fn absence(&self) -> Option<Absence> {
        let reason = self.reason.clone().filter(|_| self.state == State::Unavailable)?;
        Some(Absence { reason, lacks: self.lacks.clone(), mend: self.mend.clone() })
    }

    /// The value of a metric that has only one.
    pub fn value(&self) -> Option<&Value> {
        self.values.get("")
    }

    /// The nearest folder that is there, of a text that says where one is and isn't: see [`Metric::is_folder`].
    pub fn nearest(&self) -> Option<&str> {
        match self.values.get("nearest") {
            Some(Value::Text(folder)) => Some(folder),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self.value() {
            Some(Value::Number(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn flag(&self) -> Option<bool> {
        match self.value() {
            Some(Value::Flag(on)) => Some(*on),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self.value() {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// The numbers by item.
    pub fn numbers(&self) -> impl Iterator<Item = (&str, f64)> {
        self.values.iter().filter_map(|(key, value)| match value {
            Value::Number(v) => Some((key.as_str(), *v)),
            _ => None,
        })
    }

    /// The values of a metric whose items are numbered, in number order. As text, 10 sorts
    /// before 2.
    pub fn by_number(&self) -> Vec<(u32, f64)> {
        let mut out: Vec<_> = self
            .values
            .iter()
            .filter_map(|(key, value)| match value {
                Value::Number(v) => Some((key.parse().ok()?, *v)),
                _ => None,
            })
            .collect();
        out.sort_unstable_by_key(|&(n, _)| n);
        out
    }

    /// Whether it says the same, whenever each was read.
    pub fn same(&self, other: &Reading) -> bool {
        let Reading { state, reason, lacks, mend, at: _, values, rows, options } = self;
        (state, reason, lacks, mend) == (&other.state, &other.reason, &other.lacks, &other.mend)
            && (values, rows, options) == (&other.values, &other.rows, &other.options)
    }

    /// Whether it was right when atmosd was last heard of.
    pub fn current(&self) -> bool {
        self.state == State::Ok || self.state == State::Stale && self.reason.is_none()
    }

    /// Notes that atmosd is gone. What was read stays, and what it said about the rest is still the
    /// best there is to say. The reason is not of this reading: [`Feed::lost`] has it.
    pub fn lose(&mut self) {
        if self.state == State::Ok {
            self.state = State::Stale;
        }
    }
}

//! How a metric is read on the machine.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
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

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    pub state: State,
    /// Why the state isn't `Ok`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The thing that isn't there, such as "battery", where that is all there is to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lacks: Option<String>,
    /// What would help, if anything does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mend: Option<Json>,
    /// When it was read, in Unix milliseconds.
    pub at: i64,
    /// By item, such as a thread number. A metric with one value has the key `""`.
    pub values: BTreeMap<String, Json>,
    /// A table's rows.
    pub rows: Vec<Json>,
    /// What a choice offers on this machine.
    pub options: Vec<Json>,
}

impl Reading {
    /// The value of a metric that has only one.
    pub fn value(&self) -> &Json {
        self.values.get("").unwrap_or(&Json::Null)
    }
}

/// What there is to know of a metric itself.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Metric {
    pub name: String,
    pub kind: String,
    pub unit: String,
    /// Whether it is a setting.
    pub writable: bool,
    /// How far a slider goes, and which of its values is usual.
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub usual: Option<f64>,
}

//! What the atmosd service reports, as data. Which metrics exist, with their units and table rows, is
//! generated from the Go definitions, so a name can't be misspelt here.

mod call;
#[allow(clippy::too_many_lines, reason = "they have a line for each metric or action")]
mod generated;
mod history;
mod reading;
#[cfg(test)]
mod tests;
mod unit;
mod value;
pub mod wire;

use serde::de::DeserializeOwned;

pub use call::{Call, Step};
pub use generated::*;
pub use history::{Chart, History};
pub use reading::{Absence, Offered, Reading, State};
pub use unit::{since, size, span, storage, whole};
pub use value::Value;

/// A row of a table metric. The generated structs implement it.
pub trait Row: DeserializeOwned {
    const METRIC: Metric;
}

impl Action {
    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.iter().copied().find(|action| action.name() == name)
    }
}

impl Metric {
    pub fn from_name(name: &str) -> Option<Metric> {
        Metric::ALL.iter().copied().find(|m| m.name() == name)
    }

    /// Whether this value of it says that there is none, or that it is off.
    pub fn is_without(self, value: &Value) -> bool {
        self.without().is_some_and(|none| *value == Value::Text(none.into()))
    }
}

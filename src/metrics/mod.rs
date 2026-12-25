//! What the atmosd service reports. Which metrics exist, with their units and table rows, is
//! generated from the Go definitions, so a name can't be misspelt here.
//!
//! [`Feed`] is the window's side. A thread holds the connection: it starts atmosd when none is
//! running, asks for what the open hub shows and wakes the window when a reading lands. Changes go
//! the same way, and each is answered once atmosd has read the machine back.

mod call;
mod feed;
mod generated;
mod history;
mod link;
mod reading;
#[cfg(test)]
mod tests;
mod unit;
mod value;
pub mod wire;

use serde::de::DeserializeOwned;

pub use call::Call;
pub use feed::{End, Feed, Place, To, UNSENT, Work};
pub use generated::*;
pub use history::{Chart, History};
pub use reading::{Offered, Reading, State};
pub use unit::{span, storage, whole};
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
}

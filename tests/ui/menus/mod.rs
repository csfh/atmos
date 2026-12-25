//! Menus to choose from.

mod keyboard;
mod looks;
mod offered;
mod searched;

use crate::machine;
use atmos::metrics::{Metric, Value};
use atmos::{AppState, Hub};

/// A state whose time zone has these options, the chosen one among them.
fn choices(labels: &[String], now: &str) -> AppState {
    let mut s = machine(Hub::System);
    let mut zones = s.metrics.get(Metric::SystemTimezone).clone();
    zones.options = labels.iter().map(|l| atmos::metrics::Offered::new(l.as_str(), l.as_str())).collect();
    zones.values = [(String::new(), Value::Text(now.into()))].into();
    s.metrics.put(Metric::SystemTimezone, zones);
    s
}

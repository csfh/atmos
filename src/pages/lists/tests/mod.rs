//! What the lists show.

mod changes;
mod device;
mod entries;
mod overview;
mod services;

use crate::metrics::{Metric, Reading, State};
use crate::state::AppState;
use serde_json::json;

/// The backend's own made-up machine, so the rows are what atmosd sends.
pub fn machine() -> AppState {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let all: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut s = AppState::default();
    for (name, reading) in all {
        let mut reading = reading;
        reading["state"] = json!(if reading.get("reason").is_some() { "unavailable" } else { "ok" });
        reading["at"] = json!(1);
        let reading: Reading = serde_json::from_value(reading).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(reading.state != State::Pending);
        s.metrics.put(Metric::from_name(&name).unwrap(), reading);
    }
    s
}

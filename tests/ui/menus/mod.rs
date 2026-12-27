//! Menus to choose from.

mod keyboard;
mod looks;
mod offered;
mod searched;

use crate::{Atmosd, an_option, machine};
use atmos::{AppState, Hub};
use serde_json::json;

/// A state whose time zone has these options, the chosen one among them.
fn choices(labels: &[String], now: &str) -> AppState {
    let mut s = machine(Hub::System);
    let mut zones = s.feed.reading("system.timezone").clone();
    zones.options = labels.iter().map(|l| an_option(l.as_str(), l.as_str())).collect();
    zones.values = [(String::new(), json!(now))].into();
    s.feed.put("system.timezone", zones);
    s
}

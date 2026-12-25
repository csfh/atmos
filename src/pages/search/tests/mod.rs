//! What the search finds.

mod asked;
mod finding;
mod matching;
mod menus;

use super::settings::find;
use crate::hub::Hub;

fn first(query: &str) -> Option<(Hub, &'static str)> {
    find(query).first().map(|f| (f.hub, f.label))
}

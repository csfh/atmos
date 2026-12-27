//! The search of the sidebar.

mod arriving;
mod keyboard;
mod missing;
mod results;
mod things;

use atmos::{AppState, Hub};
use atmos_protocol::view::Result as Found;

/// What a search for this finds.
fn found(s: &mut AppState, query: &str) -> Vec<Found> {
    s.search.query = query.into();
    s.follow_searches();
    s.feed.catch_up();
    s.found().to_vec()
}

fn page_of(found: &Found) -> Hub {
    Hub::from_slug(&found.page).unwrap()
}

/// Whether it is something on this machine that has a name of its own.
fn is_thing(found: &Found) -> bool {
    !found.place.entry.is_empty()
}

/// Its name, with a star before that of a thing.
fn starred(found: &Found) -> String {
    let star = if is_thing(found) { "*" } else { "" };
    format!("{star}{}", found.label)
}

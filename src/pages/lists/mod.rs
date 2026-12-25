//! The rows of the lists on the pages, from the tables atmosd reports.

mod accounts;
mod apps;
mod changes;
mod device;
mod input;
mod look;
mod overview;
mod services;
#[cfg(test)]
mod tests;

pub use accounts::*;
pub use apps::*;
pub use changes::*;
pub use device::*;
pub use input::*;
pub use look::*;
pub use overview::*;
pub use services::*;

use crate::metrics::{Row, Unit, storage, whole};
use crate::pages::Entry;
use crate::state::AppState;

fn entries<R: Row>(s: &AppState, entry: impl Fn(R) -> Entry) -> Vec<Entry> {
    s.metrics.table::<R>().into_iter().map(entry).collect()
}

/// Puts a heading above the first row of each group: the place of that row, what tells the group from the others,
/// and its title.
fn head(rows: &mut [Entry], groups: &[(usize, &str, &str)]) {
    // Of a single group there is nothing to tell apart.
    for (at, name, title) in groups.iter().filter(|_| groups.len() > 1) {
        rows[*at].heading = Some(Box::new(Entry { heads: true, ..Entry::new(format!("heading {name}"), *title) }));
    }
}

/// Joins what there is.
pub(super) fn joined(parts: &[&str]) -> String {
    parts.iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

fn in_memory(v: f64) -> String {
    Unit::Bytes.format(v)
}

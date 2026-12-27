//! The rows of the lists on the pages, from the tables atmosd reports.

mod accounts;
mod apps;
mod changes;
mod controls;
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
pub use controls::*;
pub use device::*;
pub use input::*;
pub use look::*;
pub use overview::*;
pub use services::*;

use crate::metrics::{Row, Unit, storage, whole};
use crate::pages::Entry;
use crate::phrases::raised;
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

/// What a package, an app or a service says it is, as all of them are written here: with a capital, and without
/// a period, which only some have. It is empty if that is only the name once more.
fn described(name: &str, about: &str) -> String {
    let about = about.trim();
    let own = |said: &str| said.eq_ignore_ascii_case(name) || name.ends_with(&format!(".{said}"));
    let about = match about.strip_suffix('.') {
        // Not that of an abbreviation, or of the last of several sentences.
        Some(rest) if !rest.contains(". ") && !rest.ends_with(['.', ' ']) && !rest.ends_with("etc") => rest,
        _ => about,
    };
    if own(about) {
        return String::new();
    }
    // Names such as eBPF, and its own, are written as they are.
    let first = about.split_whitespace().next().unwrap_or_default();
    if first != name && first.chars().all(|c| c.is_ascii_lowercase()) { raised(about) } else { about.into() }
}

fn in_memory(v: f64) -> String {
    Unit::Bytes.format(v)
}

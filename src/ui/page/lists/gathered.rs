//! The rows of a list with their headings, and with one in place of each series.

use atmos_protocol::view::Entry;

/// A row, or what stands over those that follow it.
#[derive(Clone, Copy)]
pub(in crate::ui::page) struct Shown<'a> {
    pub(in crate::ui::page) entry: &'a Entry,
    pub(in crate::ui::page) heads: bool,
}

impl Shown<'_> {
    pub(in crate::ui::page) fn row(entry: &Entry) -> Shown<'_> {
        Shown { entry, heads: false }
    }
}

/// These with a single row for each series, and below their headings, if they are `whole`. Who searches wants to
/// see each, and needs no headings.
pub(super) fn gathered(all: Vec<&Entry>, whole: bool) -> Vec<Shown<'_>> {
    if whole { all.into_iter().flat_map(with_heading).collect() } else { all.into_iter().map(Shown::row).collect() }
}

/// The heading that stands over an entry, and then what stands for it.
fn with_heading(entry: &Entry) -> impl Iterator<Item = Shown<'_>> {
    let heading = entry.heading.as_deref().map(|entry| Shown { entry, heads: true });
    let own = (!entry.later).then(|| Shown::row(entry.stands_for.as_deref().unwrap_or(entry)));
    heading.into_iter().chain(own)
}

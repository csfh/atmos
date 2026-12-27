//! What is wrong with this machine.

use crate::hub::Hub;
use crate::metrics::{Action, Call, DiagnosticsProblemsRow, Metric, Metric as M};
use crate::pages::lists::device::show_usage;
use crate::pages::lists::services::mends;
use crate::pages::lists::{entries, storage};
use crate::pages::{Button, Detail, Entry, Mark, setting};
use crate::phrases::{capital, sentence};
use crate::state::AppState;

/// What is wrong with a thing, and what to do about it.
pub fn wrong(r: &DiagnosticsProblemsRow) -> Detail {
    if r.unread == Some(true) {
        return sentence(&format!("Couldn't be read: {}", r.reason)).into();
    }
    let reason = r.advice.as_ref().map_or(r.reason.clone(), |advice| format!("{}. {advice}", r.reason));
    // Of a large disk a few percent are a lot.
    let left = r.free.map(|free| format!("{} free", storage(free))).unwrap_or_default();
    Detail::from(capital(&reason)).and(left)
}

/// What is wrong. What is ignored comes last, and quietly.
pub fn problems(s: &AppState) -> Vec<Entry> {
    let mut all = entries(s, |r: DiagnosticsProblemsRow| {
        let table = r.table.as_deref().and_then(Metric::from_name);
        let row = r.row.as_deref().unwrap_or_default();
        // What can't be read on this page isn't counted, and is gone on the next.
        let unread = r.unread == Some(true);
        let (title, leads) = match table {
            Some(table @ (M::DisksMounted | M::DisksDrives)) => {
                (format!("Disks: {}", r.title), Some((table, String::new())))
            }
            Some(table) => (r.title.clone(), Some((table, r.title.clone()))),
            None if unread => {
                (setting(&r.name).to_string(), Metric::from_name(&r.name).map(|metric| (metric, String::new())))
            }
            None => (r.title.clone(), None),
        };
        let ignored = r.ignored == Some(true);
        let ignore = Call::new(Action::DiagnosticsIgnore).with("name", &*r.name).with("on", !ignored);
        let leads = leads.and_then(|(metric, sought)| {
            let mut home = crate::pages::home_of(metric)?;
            // To the very row, as others of the list may be fine.
            home.thing = home.key.as_ref().filter(|_| !unread).map(|list| crate::pages::Thing {
                place: format!("{list} {row}"),
                name: sought.clone(),
                look: crate::pages::Look::Page,
            });
            Some((home, sought))
        });
        let page = leads.as_ref().map_or(Hub::Diagnostics, |(home, _)| home.hub);
        let reason = wrong(&r);
        // What its own page has for it, without going there.
        let asides = match table {
            Some(table @ (M::ServicesSystem | M::ServicesUser)) => {
                mends(table == M::ServicesUser, row, &r.title, r.starting.as_deref()).into()
            }
            Some(M::DisksMounted) if r.explorable == Some(true) => vec![show_usage(row)],
            _ => Vec::new(),
        };
        let entry = Entry::new(r.name, title).detail(reason).alert(!unread && !ignored);
        let entry = Entry { asides, leads, ..entry.mark(Mark::Page(page)) };
        if unread {
            return entry;
        }
        let entry = entry.button(Button::run(if ignored { "Stop ignoring" } else { "Ignore" }, ignore));
        // In the user's own files. Once one is saved, Hyprland reads it again.
        match r.file {
            Some(file) => entry.button(Button::run("Edit", Call::new(Action::DiagnosticsEdit).with("file", file))),
            None => entry,
        }
    });
    all.sort_by_key(|entry| !entry.alert);
    all
}

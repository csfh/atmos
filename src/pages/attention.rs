//! What is wrong with the machine, in short.

use super::{home_of, lists};
use crate::hub::Hub;
use crate::metrics::{DiagnosticsProblemsRow, Metric, State};
use crate::phrases::sentence;
use crate::state::AppState;

/// How many things need attention.
pub fn troubles(s: &AppState) -> usize {
    known(s, false).len()
}

/// How many of them the sidebar counts beside a page.
pub fn troubles_on(s: &AppState, hub: Hub) -> usize {
    if hub == Hub::Sentinel { troubles(s) } else { 0 }
}

/// What `system.restart_needed` says instead of a reason.
pub(super) const NO_RESTART: &str = "No";

/// Whether the machine should be restarted, once that is known.
pub fn restart_due(s: &AppState) -> Option<bool> {
    s.metrics.text(Metric::SystemRestartNeeded).map(|why| why != NO_RESTART)
}

/// The problems that somebody ignores, or that nobody does. What can't be read on the open page is told there, and is
/// no problem any more once another page is open.
fn known(s: &AppState, ignored: bool) -> Vec<DiagnosticsProblemsRow> {
    let mut all = s.metrics.table::<DiagnosticsProblemsRow>();
    all.retain(|r| r.unread != Some(true) && (r.ignored == Some(true)) == ignored);
    all
}

/// That so many things need attention, in words.
pub fn need_attention(troubles: usize) -> String {
    format!("{troubles} {} attention", if troubles == 1 { "thing needs" } else { "things need" })
}

/// How the machine is, for a page that sums it up: whether something needs attention, or None while
/// that isn't known, what to say, and more about it.
pub fn wellness(s: &AppState) -> (Option<bool>, String, String) {
    let now = s.metrics.get(Metric::DiagnosticsProblems);
    match (now.state, &now.reason) {
        (State::Ok | State::Stale, _) => {}
        (State::Pending, _) if s.alone() => {
            return (None, "Couldn't check for problems".into(), "Not connected".into());
        }
        (State::Pending, _) => return (None, "Checking for problems".into(), WATCHED.into()),
        (_, reason) => {
            let why = reason.as_deref().unwrap_or("the Atmos service gave no reason");
            return (None, "Couldn't check for problems".into(), sentence(why));
        }
    }
    let new = known(s, false);
    match (new.len(), known(s, true).len()) {
        (0, 0) => (Some(false), "Nothing needs attention".into(), WATCHED.into()),
        (0, n) => (Some(false), "Nothing needs attention".into(), format!("{n} ignored")),
        (n, _) => (Some(true), need_attention(n), summed_up(&new)),
    }
}

/// What is wrong, in one line: one problem with its reason, or the names of several by the page that has them.
fn summed_up(all: &[DiagnosticsProblemsRow]) -> String {
    if let [one] = all {
        return format!("{}: {}", one.title, lists::wrong(one));
    }
    // Hyprland has no page. Which files and lines they are would be long.
    let of = |r: &DiagnosticsProblemsRow| match r.table.as_deref().and_then(Metric::from_name).and_then(home_of) {
        Some(home) => (Some(home.hub.label()), r.title.clone()),
        None => (None, "Hyprland's configuration".to_string()),
    };
    let mut pages: Vec<(Option<&str>, Vec<String>)> = Vec::new();
    for (page, name) in all.iter().map(of) {
        match pages.iter_mut().find(|(own, _)| *own == page) {
            Some((_, names)) if !names.contains(&name) => names.push(name),
            Some(_) => {}
            None => pages.push((page, vec![name])),
        }
    }
    let told = pages.iter().map(|(page, names)| match page {
        Some(page) => format!("{page}: {}", few(names)),
        None => few(names),
    });
    told.collect::<Vec<_>>().join(" · ")
}

/// Names in one line: all of three, or else the first two and how many there are besides.
pub fn few(names: &[impl AsRef<str>]) -> String {
    let first = |n: usize| names.iter().take(n).map(AsRef::as_ref).collect::<Vec<_>>().join(", ");
    match names.len() {
        n @ 0..=3 => first(n),
        n => format!("{}, and {} more", first(2), n - 2),
    }
}

const WATCHED: &str = "Disks, drives, services, and Hyprland's configuration";

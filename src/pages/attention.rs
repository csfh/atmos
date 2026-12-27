//! What is wrong with the machine, in short.

use super::{Entry, lists};
use crate::metrics::{DiagnosticsProblemsRow, Metric, State};
use crate::phrases::sentence;
use crate::state::AppState;

/// How many things need attention.
pub fn troubles(s: &AppState) -> usize {
    counted(s, false)
}

/// How many problems there are that somebody ignores, or that nobody does. What can't be read on the open page is told
/// there, and is no problem any more once another page is open.
fn counted(s: &AppState, ignored: bool) -> usize {
    let all = s.metrics.table::<DiagnosticsProblemsRow>();
    all.iter().filter(|r| r.unread != Some(true) && (r.ignored == Some(true)) == ignored).count()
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
    let alert: Vec<_> = lists::problems(s).into_iter().filter(|e| e.alert).collect();
    match (alert.len(), counted(s, true)) {
        (0, 0) => (Some(false), "Nothing needs attention".into(), WATCHED.into()),
        (0, n) => (Some(false), "Nothing needs attention".into(), format!("{n} ignored")),
        (n, _) => (Some(true), need_attention(n), summed_up(&alert)),
    }
}

/// What is wrong, in one line: one problem with its reason, or the names of several by the page that has them.
fn summed_up(all: &[Entry]) -> String {
    let of = |entry: &Entry| entry.leads.as_ref().map(|(home, _)| home.hub.label());
    // The page says itself what kind of thing it is.
    let bare = |entry: &Entry| {
        let kind = format!("{}: ", of(entry).unwrap_or("Hyprland"));
        entry.title.strip_prefix(&kind).unwrap_or(&entry.title).to_string()
    };
    if let [one] = all {
        return format!("{}: {}", bare(one), one.detail);
    }
    // Hyprland has no page. Which files and lines they are would be long.
    let name = |entry: &Entry| of(entry).map_or("Hyprland's configuration".to_string(), |_| bare(entry));
    let mut pages: Vec<(Option<&str>, Vec<String>)> = Vec::new();
    for entry in all {
        let (page, name) = (of(entry), name(entry));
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

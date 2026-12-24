//! What is wrong with the machine, in short.

use super::lists;
use crate::metrics::{Metric, State};
use crate::state::AppState;

/// How many things need attention. What can't be read on the open page is told there, and is no
/// problem any more once another page is open: it has the name of a metric, which is one word.
pub fn troubles(s: &AppState) -> usize {
    let all = s.metrics.table::<crate::metrics::DiagnosticsProblemsRow>();
    all.iter().filter(|r| r.name.contains(' ') && !s.prefs.ignores(&problem_key(&r.name, &r.reason))).count()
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
            return (None, "Couldn't check for problems".into(), crate::ui::kit::sentence(why));
        }
    }
    let (alert, quiet): (Vec<_>, Vec<_>) =
        lists::problems(s).into_iter().filter(|e| e.key.contains(' ')).partition(|e| e.alert);
    let named = few(&alert.iter().map(|e| e.title.as_str()).collect::<Vec<_>>());
    match (alert.len(), quiet.len()) {
        (0, 0) => (Some(false), "Nothing needs attention".into(), WATCHED.into()),
        (0, n) => (Some(false), "Nothing needs attention".into(), format!("{n} ignored")),
        (n, _) => (Some(true), need_attention(n), named),
    }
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

/// What a problem is ignored by. Something else that is wrong with the same thing is another one,
/// and so is a disk with next to nothing left, which was only getting full before.
pub fn problem_key(name: &str, reason: &str) -> String {
    // Its complaints are numbered as they come.
    let name = name.strip_prefix("Hyprland ").map_or(name, |_| "Hyprland");
    match reason.strip_suffix(" % full").and_then(|used| used.parse::<f64>().ok()) {
        Some(used) if used >= 99.0 => format!("{name}: full to the brim"),
        Some(_) => format!("{name}: full"),
        None => format!("{name}: {reason}"),
    }
}

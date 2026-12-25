//! Many changes of one setting that are told as one.

use std::time::{SystemTime, UNIX_EPOCH};

use super::displays::OfDisplay;
use crate::metrics::{Action, AtmosChangesRow, Kind, Metric};

/// One change for the many of a slider that is moved step by step, from the first value to the last.
pub(super) fn at_once(rows: Vec<AtmosChangesRow>) -> Vec<AtmosChangesRow> {
    /// How far apart two steps may be, in milliseconds.
    const PAUSE: f64 = 60_000.0;
    let mut out: Vec<AtmosChangesRow> = Vec::new();
    let mut reached = f64::MAX;
    for row in rows {
        // The latest is first.
        let light = Action::DisplaysSetBrightness.name();
        let same = out.last().filter(|later| later.name == light && row.name == light && reached - row.at < PAUSE);
        if let Some((later, earlier)) =
            same.and_then(|later| OfDisplay::read(&later.now).zip(OfDisplay::read(&row.now)))
            && later.display == earlier.display
            && earlier.was != later.now
        {
            let all = format!("{}: {} → {}", later.display, earlier.was, later.now);
            reached = row.at;
            out.last_mut().expect("it is the last").now = all;
            continue;
        }
        let follows = out.last_mut().filter(|later| {
            Metric::from_name(&row.name).is_some_and(|m| m.kind() == Kind::Level)
                && (later.name == row.name && later.was.as_ref() == Some(&row.now))
                && (row.was.is_some() && row.was.as_ref() != Some(&later.now))
                && reached - row.at < PAUSE
        });
        reached = row.at;
        match follows {
            Some(later) => later.was = row.was,
            None => out.push(row),
        }
    }
    out
}

/// How many values the tooltip of a change tells.
pub(super) const TOLD: usize = 10;

/// Changes of one setting that somebody went on with, as with one theme after the other.
pub(super) struct Tries {
    /// From what it was before the first to what it is since the last.
    pub(super) row: AtmosChangesRow,
    /// What it was meanwhile, the first included. The latest is first.
    pub(super) steps: Vec<String>,
}

/// One row for changes of the same setting that follow each other closely.
pub(super) fn tried(rows: Vec<AtmosChangesRow>) -> Vec<Tries> {
    /// How long somebody looks at one before the next, in milliseconds.
    const LOOK: f64 = 5.0 * 60_000.0;
    let mut out: Vec<Tries> = Vec::new();
    let mut reached = f64::MAX;
    for row in rows {
        let goes_on = out.last_mut().filter(|later| {
            let setting = later.row.name == row.name && Metric::from_name(&row.name).is_some();
            setting && row.was.is_some() && later.row.was.as_ref() == Some(&row.now) && reached - row.at < LOOK
        });
        reached = row.at;
        match goes_on {
            Some(later) => {
                later.steps.extend(row.was.clone());
                later.row.was = row.was;
                // It stays the same row when there is one more.
                later.row.id = row.id;
            }
            None => out.push(Tries { steps: row.was.clone().into_iter().collect(), row }),
        }
    }
    out
}

/// Which of the groups a change is in by its age, of which its row tells days from the first whole one on.
pub(super) fn past(at: f64) -> (&'static str, &'static str) {
    const DAY: f64 = 86_400_000.0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0;
    match (now - at) / DAY {
        days if days < 1.0 => ("day", "Last 24 hours"),
        days if days < 7.0 => ("week", "Last 7 days"),
        days if days < 30.0 => ("month", "Last 30 days"),
        _ => ("older", "Older changes"),
    }
}

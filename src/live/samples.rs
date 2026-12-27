//! The recent samples of processor usage.

use crate::metrics::{Chart, Metric};
use crate::state::AppState;

/// How far back the recent samples of processor usage go, in milliseconds.
pub const RECENT: i64 = 120_000;

/// What one point of it stands for. atmosd reads the processor this often while no window is open.
pub const STEP: i64 = 10_000;

/// Keeps the recent samples, with those that atmosd recorded before the page was open. Says whether
/// there are others, which may equal the last.
pub(super) fn sample(s: &mut AppState) -> bool {
    /// Samples further apart than this don't belong together. atmosd records one every ten seconds.
    const GAP: i64 = 30_000;
    let mut new = false;
    let usage = s.metrics.get(Metric::CpuUsage);
    let (at, now) = (usage.at, usage.number());
    let last = s.charts.recent.last().map(|(at, _)| *at);
    if let Some(v) = now.filter(|_| last.is_none_or(|last| at > last)) {
        if last.is_none_or(|last| at - last > GAP) {
            s.charts.recent.clear();
            s.metrics.look_back(&Chart { metric: Metric::CpuUsage, span_ms: RECENT + GAP, points: 15 });
        }
        s.charts.recent.push((at, v as f32));
        // The last one that is too old says where the line comes from, and all of its step are averaged.
        let old = s.charts.recent.partition_point(|(then, _)| at - then > RECENT + 2 * STEP);
        s.charts.recent.drain(..old.saturating_sub(1));
        new = true;
    }
    if let Some(past) = s.metrics.take_past()
        && let Some(&(newest, _)) = s.charts.recent.last()
    {
        let steps = past.points.get("").map(Vec::as_slice).unwrap_or_default();
        for [begun, average, ..] in steps.iter().rev() {
            let then = *begun as i64 + past.step_ms / 2;
            let first = s.charts.recent[0].0;
            if first - then > GAP || newest - first > RECENT {
                break;
            }
            // Of what was seen here there are more samples already.
            if then < first {
                s.charts.recent.insert(0, (then, *average as f32));
                new = true;
            }
        }
    }
    new
}

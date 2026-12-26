//! What atmosd is asked over the connection.

use std::collections::BTreeMap;
use std::os::unix::net::UnixStream;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value as Json, json};

use crate::metrics::{Chart, Metric, wire};

/// The ids of requests, which their answers carry.
const WATCH: u32 = 1;
pub const REFRESH: u32 = 2;

/// The chart of a metric has this plus its place among all metrics.
pub(super) const CHARTS: u32 = 1000;

/// Asks for what [`Link::past`] does.
pub(super) const PAST: u32 = 3;

/// Asks for what [`Link::pictures`] does.
pub(super) const PICTURES: u32 = 4;

/// Changes and actions are numbered from here.
pub const JOBS: u32 = 1_000_000;

pub(super) fn watch(stream: &UnixStream, metrics: &[Metric]) -> std::io::Result<()> {
    let names: Vec<_> = metrics.iter().map(|m| m.name()).collect();
    send(stream, &json!({"id": WATCH, "op": "metrics.watch", "names": names}))
}

pub(super) fn ask_chart(stream: &UnixStream, chart: &Chart) -> std::io::Result<()> {
    ask_history(stream, CHARTS + chart.metric as u32, chart)
}

pub(super) fn ask_history(stream: &UnixStream, id: u32, chart: &Chart) -> std::io::Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    let body = json!({
        "id": id, "op": "metrics.history", "names": [chart.metric.name()],
        "since": now - chart.span_ms, "until": now, "points": chart.points,
    });
    send(stream, &body)
}

pub(super) fn ask_pictures(stream: &UnixStream, files: &BTreeMap<String, String>) -> std::io::Result<()> {
    send(stream, &json!({"id": PICTURES, "op": "pictures.get", "value": files}))
}

pub(super) fn send(stream: &UnixStream, body: &Json) -> std::io::Result<()> {
    wire::write(stream, body)
}

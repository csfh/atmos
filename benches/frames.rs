//! How long the window takes to draw, without a display: `just bench`, or `just bench sound` for one page.
//! For every page the middle of many runs, in milliseconds: opening it, and drawing it anew after a change.

use std::time::Instant;

use atmos::metrics::Metric;
use atmos::{AppState, Hub, view};
use rune::{Env, Runtime};
use serde_json::{Map, Value as Json, json};

const SIZE: (f32, f32) = (1040.0, 720.0);
const FRAME: f64 = 1.0 / 60.0;
const OPENED: usize = 15;
const REDRAWN: usize = 60;

fn main() {
    // Cargo itself adds `--bench`.
    let only = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let readings = readings();
    let (mut opened, mut redrawn) = (0.0, 0.0);
    println!("{:<16} {:>8} {:>8}", "page", "open", "redraw");
    for &hub in Hub::ALL.iter().filter(|hub| only.as_deref().is_none_or(|slug| hub.slug() == slug)) {
        let open = middle((0..OPENED).map(|_| open(hub, &readings).1).collect());
        let (mut rt, _) = self::open(hub, &readings);
        for _ in 0..90 {
            rt.frame(FRAME);
        }
        let redraw = middle(
            (0..REDRAWN)
                .map(|_| {
                    rt.invalidate();
                    timed(|| rt.frame(FRAME)).1
                })
                .collect(),
        );
        println!("{:<16} {open:>8.3} {redraw:>8.3}", hub.slug());
        opened += open;
        redrawn += redraw;
    }
    println!("{:<16} {opened:>8.3} {redrawn:>8.3}", "all");
}

/// The window on this page up to its first frame, and how long that took.
fn open(hub: Hub, readings: &Map<String, Json>) -> (Runtime<AppState>, f64) {
    let mut state = AppState { active_hub: hub, ..AppState::default() };
    state.still.pointer_at = Some((0.0, 0.0));
    for (name, reading) in readings {
        state.metrics.put(Metric::from_name(name).unwrap(), serde_json::from_value(reading.clone()).unwrap());
    }
    timed(|| {
        let mut rt = Runtime::new(state, view, SIZE, Env::new(true, 1.0));
        rt.frame(FRAME);
        rt
    })
}

/// What atmosd would send on its made-up machine, as in `tests/ui`.
fn readings() -> Map<String, Json> {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let mut all: Map<String, Json> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    for reading in all.values_mut() {
        reading["state"] = json!(if reading.get("reason").is_some() { "unavailable" } else { "ok" });
        reading["at"] = json!(1);
    }
    all
}

fn timed<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let done = work();
    (done, start.elapsed().as_secs_f64() * 1000.0)
}

fn middle(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    all[all.len() / 2]
}

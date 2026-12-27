//! How long the window takes to draw, without a display: `just bench`, or `just bench sound` for one page.
//! For every page the middle of many runs, in milliseconds: opening it, and drawing it anew after a change.

#[path = "../tests/standin/mod.rs"]
#[allow(dead_code, unused_imports, reason = "the tests use the rest of it")]
mod standin;

use std::time::Instant;

use atmos::feed::Feed;
use atmos::theme::FAMILIES;
use atmos::{AppState, Hub, view};
use rune::{Env, Runtime};
use standin::Standin;

const SIZE: (f32, f32) = (1040.0, 720.0);
const FRAME: f64 = 1.0 / 60.0;
const OPENED: usize = 15;
const REDRAWN: usize = 60;

fn main() {
    // Cargo itself adds `--bench`.
    let only = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let (mut opened, mut redrawn) = (0.0, 0.0);
    println!("{:<16} {:>8} {:>8}", "page", "open", "redraw");
    for &hub in Hub::ALL.iter().filter(|hub| only.as_deref().is_none_or(|slug| hub.slug() == slug)) {
        let (mut rt, first) = open(hub, told(hub));
        let mut times = vec![first];
        for _ in 1..OPENED {
            let feed = std::mem::take(&mut rt.state.feed);
            let time;
            (rt, time) = open(hub, feed);
            times.push(time);
        }
        let open = middle(times);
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

/// What the window has of this page, on the machine that atmosd's own tests have made up.
fn told(hub: Hub) -> Feed {
    let mut feed = Feed::default();
    feed.reach(Standin::start(true));
    feed.show(hub);
    feed.catch_up();
    feed
}

/// The window on this page up to its first frame, and how long that took.
fn open(hub: Hub, feed: Feed) -> (Runtime<AppState>, f64) {
    let mut state = AppState { active_hub: hub, feed, ..AppState::default() };
    state.still.pointer_at = Some((0.0, 0.0));
    timed(|| {
        let mut rt = Runtime::new(state, view, SIZE, Env::new(true, 1.0));
        rt.set_font_families(FAMILIES.0, &format!("ui-monospace, {}", FAMILIES.1));
        rt.frame(FRAME);
        rt
    })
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

//! How busy each processor thread is.

use rune::{El, Side, col, el, row};

use super::{caption, line, shown};
use crate::metrics::{Metric, Unit, Value};
use crate::pages;
use crate::theme::{radius, type_};
use crate::ui::kit::{LIVE, Ui, card, placeholder, tipped};

/// How high the bar of a thread is.
const THREAD: f32 = 48.0;

/// How busy each thread is.
pub(super) fn threads(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let usage = s.metrics.get(Metric::CpuThreadUsage);
    let bars = usage.by_number();
    let frequency =
        s.metrics.number(Metric::CpuFrequency).map(|v| format!(" at {}", Unit::Hertz.format(v))).unwrap_or_default();
    let said = caption(
        u,
        Metric::CpuThreadUsage,
        format!("{} in use across {} threads{frequency}", shown(u, Metric::CpuUsage), bars.len()),
    );
    card(p)
        .key("threads-card")
        .padding(14.0)
        .gap(10.0)
        .child(if said.is_none() {
            placeholder(p, el().key("threads").w_full().h(THREAD).radius(p.corner(radius::CONTROL)))
        } else {
            thread_bars(u, &bars, usage.current())
        })
        .child(line(p, "caption", said, type_::HINT, p.t.text_secondary, 240.0).wrap())
}

/// One bar per processor thread, from 0 to 100 percent, in thread order. `current` is false when
/// the values are old, which greys them. There is no room to name them, so each tells its name and value
/// where the pointer is.
fn thread_bars(u: &Ui, threads: &[(u32, f64)], current: bool) -> El {
    const PER_ROW: usize = 64;
    let p = u.p;
    let height = THREAD;
    let gap = if threads.len() > 24 { 3.0 } else { 5.0 };
    let rows = threads.chunks(PER_ROW).enumerate().map(|(i, chunk)| {
        let bars = chunk.iter().map(|&(thread, percent)| {
            let ratio = (percent as f32 / 100.0).clamp(0.0, 1.0);
            let (key, name) = (format!("thread-{thread}"), format!("Thread {thread}"));
            let share = pages::write(Metric::CpuUsage, &Value::Number(percent));
            let told = if current { format!("{name}: {share}") } else { name.clone() };
            let bar = p
                .track(col())
                .key(key.clone())
                .role("meter")
                .label(name)
                .range_value(percent, 0.0, 100.0)
                .grow(1.0)
                .h(height)
                .radius(p.corner(3.0))
                .clip_rounded(p.corner(3.0))
                .justify_end()
                .motion(LIVE)
                .child(el().key("level").w_full().h(ratio * height).fill(if current {
                    p.level(ratio)
                } else {
                    p.t.control_off
                }));
            tipped(u, bar, &key, &told, (Side::Top, 0.0))
        });
        row().key(format!("row-{i}")).w_full().gap(gap).children(bars)
    });
    col().key("threads").w_full().min_h(height).gap(6.0).children(rows)
}

//! How busy each processor thread is.

use atmos_protocol::view::{Busy, Thread};
use rune::{El, Side, col, el, row};

use super::{UNREAD, line, told};
use crate::theme::{radius, type_};
use crate::ui::kit::{LIVE, Ui, card, placeholder, tipped};

/// How high the bar of a thread is.
const THREAD: f32 = 48.0;

pub(super) fn threads(u: &Ui, of: &Busy) -> El {
    let (p, said) = (u.p, told(u, &of.caption, UNREAD));
    let bars = match said {
        None => placeholder(p, el().key("threads").w_full().h(THREAD).radius(p.corner(radius::CONTROL))),
        Some(_) => bars(u, of),
    };
    let caption = line(p, "caption", said, type_::HINT, p.t.text_secondary, 240.0).wrap();
    card(p).key("threads-card").padding(14.0).gap(10.0).child(bars).child(caption)
}

/// One bar for each, from 0 to 100 percent.
fn bars(u: &Ui, of: &Busy) -> El {
    const PER_ROW: usize = 64;
    let gap = if of.threads.len() > 24 { 3.0 } else { 5.0 };
    let rows = of.threads.chunks(PER_ROW).enumerate().map(|(i, some)| {
        row().key(format!("row-{i}")).w_full().gap(gap).children(some.iter().map(|thread| bar(u, thread, of.old)))
    });
    col().key("threads").w_full().min_h(THREAD).gap(6.0).children(rows)
}

/// There is no room to name it, so it tells its name and value where the pointer is. An old one is grey.
fn bar(u: &Ui, of: &Thread, old: bool) -> El {
    let p = u.p;
    let ratio = (of.usage as f32 / 100.0).clamp(0.0, 1.0);
    let key = format!("thread-{}", of.number);
    let told = if old { of.name.clone() } else { format!("{}: {}", of.name, of.says) };
    let color = if old { p.t.control_off } else { p.level(ratio) };
    let bar = p
        .track(col())
        .key(&*key)
        .role("meter")
        .label(&*of.name)
        .range_value(of.usage, 0.0, 100.0)
        .grow(1.0)
        .h(THREAD)
        .radius(p.corner(3.0))
        .clip_rounded(p.corner(3.0))
        .justify_end()
        .motion(LIVE)
        .child(el().key("level").w_full().h(ratio * THREAD).fill(color));
    tipped(u, bar, &key, &told, (Side::Top, 0.0))
}

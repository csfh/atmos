//! Meters: how full something is.

use atmos_protocol::view::Meter;
use rune::{Color, El, Spring, el};

use super::Ui;
use crate::theme::Paint;

/// How a level goes from one reading to the next. The window draws for as long as anything moves,
/// and levels move every second or two, so it is as short as still looks like a movement.
pub const LIVE: Spring = Spring::new(0.12, 0.0);

/// A share as it is drawn, in steps that can be seen: a slow drift would keep it moving all the time.
pub fn stepped(ratio: f32) -> f32 {
    (ratio * 200.0).round() / 200.0
}

/// How full something is, in the color for that much of it.
pub fn meter(u: &Ui, of: &Meter) -> El {
    let level = of.level.clamp(0.0, 1.0) as f32;
    let color = if of.charge { u.p.charge(level, of.draining) } else { u.p.level(level) };
    meter_in(u.p, &of.label, of.level, color)
}

fn meter_in(p: Paint, label: &str, ratio: f64, color: Color) -> El {
    let ratio = ratio.clamp(0.0, 1.0) as f32;
    p.track(el().key("meter"))
        .role("meter")
        .label(label)
        .range_value(f64::from(ratio), 0.0, 1.0)
        .w_full()
        .h(6.0)
        .radius(3.0)
        .clip_rounded(3.0)
        .motion(LIVE)
        .child(el().key("level").w_frac(stepped(ratio)).h(6.0).radius(3.0).fill(color))
}

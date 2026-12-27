//! Tiles, meters and small charts.

use rune::tok::space;
use rune::{Color, El, Icon, Spring, col, el, icon, row, text};

use super::buttons::Pressed;
use super::skeletons::skeleton_line;
use super::surfaces::{card, icon_badge};
use super::tips::told_whole;
use super::{ROW_PAD, Ringed, Ui};
use crate::metrics::Metric;
use crate::pages::Found;
use crate::state::{AppState, RECENT, RECENT_STEP};
use crate::theme::{Paint, type_};
use crate::ui::icons;

/// An icon, a name and a state. The labels are hidden from screen readers: the caller labels the
/// tile as a whole. Without a state it is being read.
pub fn tile(u: &Ui, key: &str, glyph: &'static Icon, label: &str, on: bool, state: Option<&str>) -> El {
    let p = u.p;
    let state = match state {
        None => skeleton_line(p, "state", type_::CAPTION, 40.0),
        Some(state) => {
            let words = text(state).font(type_::CAPTION).color(p.t.text_secondary).truncate();
            told_whole(u, words, &format!("{key} state"), state, type_::CAPTION)
        }
    };
    let labels = col()
        .key("labels")
        .a11y_hidden()
        .grow(1.0)
        .min_w(0.0)
        .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
        .child(state);
    card(p).key(key).child(
        row().key("tile").h(54.0).px(ROW_PAD).gap(space::S3).center_y().child(icon_badge(p, glyph, on)).child(labels),
    )
}

pub const TILE_PAD: f32 = 14.0;

/// One vital: what it is, how much, and `visual` under it. `caption` puts the number in context.
/// What there is none of is being read. With somewhere to lead `to`, it is a button that says all of it.
pub fn stat_tile(
    u: &Ui,
    (key, to): (&'static str, Option<Found>),
    label: &str,
    value: Option<String>,
    caption: Option<String>,
    visual: El,
) -> El {
    let p = u.p;
    let name = label.to_string();
    let about = [value.as_deref(), caption.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    // What it is about may depend on what the machine has.
    let label = match label {
        "" => skeleton_line(p, "label", type_::LABEL, 64.0),
        label => text(label).key("label").font(type_::LABEL).color(p.t.text_secondary),
    };
    let value = match value {
        None => skeleton_line(p, "value", type_::METRIC, 64.0),
        Some(value) => text(value).key("value").font(type_::METRIC).color(p.t.text),
    };
    let caption = match caption {
        None => skeleton_line(p, "caption", type_::CAPTION, 112.0),
        Some(caption) => {
            let words = text(&*caption).font(type_::CAPTION).color(p.t.text_secondary).truncate();
            told_whole(u, words, &format!("{key} caption"), &caption, type_::CAPTION)
        }
    };
    let tile = card(p).key(key).padding(TILE_PAD).gap(2.0);
    let visual = el().key("visual").w_full().my(6.0).child(visual);
    let Some(to) = to else { return tile.child(label).child(value).child(visual).child(caption) };
    let chevron = icon(&icons::CHEVRON, 14.0).key("chevron").color(p.text_tertiary);
    let head = row().key("head").w_full().justify_between().center_y().child(label).child(chevron);
    tile.role("button")
        .label(name)
        .description(about)
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.98)
        .pressed(move |s: &mut AppState| s.lead(&to, key))
        .children([head, value, visual, caption].map(El::a11y_hidden))
}

/// How a level goes from one reading to the next. The window draws for as long as anything moves,
/// and levels move every second or two, so it is as short as still looks like a movement.
pub const LIVE: Spring = Spring::new(0.12, 0.0);

/// A share as it is drawn, in steps that can be seen: a slow drift would keep it moving all the time.
pub fn stepped(ratio: f32) -> f32 {
    (ratio * 200.0).round() / 200.0
}

pub fn meter(p: Paint, label: &str, ratio: f64) -> El {
    meter_in(p, label, ratio, p.level(ratio.clamp(0.0, 1.0) as f32))
}

/// How full the battery is.
pub fn charge_meter(u: &Ui, percent: f64) -> El {
    let running_down = u.s.metrics.text(Metric::BatteryState) == Some("Discharging");
    let left = percent / 100.0;
    meter_in(u.p, "Battery charge", left, u.p.charge(left as f32, running_down))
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

/// Samples from 0 to 100, each with its time, as a line over a faint fill. The newest is at the
/// right. Without enough of them the line begins further in, so its pace never changes.
/// The scale follows the highest, with a floor so an idle machine draws a low line rather than noise.
pub fn sparkline(p: Paint, label: &str, samples: &[(i64, f32)], height: f32) -> El {
    let ground = el().key("ground").absolute(0.0, height - 1.0).w_full().h(1.0).fill(p.t.control_track).a11y_hidden();
    let frame = el().key("sparkline").role("image").label(label).w_full().h(height).child(ground);
    let points = evened(samples);
    if points.len() < 2 {
        return frame; // one says nothing about how it went
    }
    let line = straightened(&trail(&points, height));
    let mut area = line.clone();
    area.extend([[line[line.len() - 1][0], height], [TRAIL, height]]);
    let shape = rune::shape::Shape::new().view_box(TRAIL, height);
    frame.shape(shape.fill(area, p.accent.alpha(0.12)).stroke(line, 1.5, p.accent))
}

/// A line from left to right without the points that hardly bend it. Rune draws each piece by itself, and the
/// soft edges of two lie over each other where they meet: a joint every other pixel makes the line rough.
pub fn straightened(line: &[[f32; 2]]) -> Vec<[f32; 2]> {
    /// How far from where it was a point may end up, in pixels.
    const OFF: f32 = 0.3;
    let Some((&first, rest)) = line.split_first() else { return Vec::new() };
    let mut out = vec![first];
    let (mut from, mut last) = (first, first);
    // How steep a piece from there may be, to pass all points since closely enough.
    let (mut least, mut most) = (f32::NEG_INFINITY, f32::INFINITY);
    for &to in rest {
        let steep = |from: [f32; 2], by: f32| (to[1] + by - from[1]) / (to[0] - from[0]);
        if last != from && !(to[0] > from[0] && (least..=most).contains(&steep(from, 0.0))) {
            out.push(last);
            from = last;
            (least, most) = (f32::NEG_INFINITY, f32::INFINITY);
        }
        if to[0] > from[0] {
            (least, most) = (least.max(steep(from, -OFF)), most.min(steep(from, OFF)));
        } else if to != from {
            // Straight up or down, which nothing after it goes on with.
            (least, most) = (f32::INFINITY, f32::NEG_INFINITY);
        }
        last = to;
    }
    if last != from {
        out.push(last);
    }
    out
}

/// How wide the line of a [`sparkline`] is before it is stretched to its place.
const TRAIL: f32 = 300.0;

/// One point for each step of time, the average of what was read in it. What atmosd read before the window was
/// open is like that already, and every second drawn by itself would be a jagged end on a smooth line. The
/// newest is the average of the last such time, so that it doesn't jump as a step begins.
fn evened(samples: &[(i64, f32)]) -> Vec<(i64, f32)> {
    let Some(&(newest, _)) = samples.last() else { return Vec::new() };
    let average = |of: &[(i64, f32)]| of.iter().map(|(_, v)| *v).sum::<f32>() / of.len() as f32;
    let steps = samples.chunk_by(|(a, _), (b, _)| a.div_euclid(RECENT_STEP) == b.div_euclid(RECENT_STEP));
    // The middle of what was read, not of the step, as it may have begun late.
    let middle = |of: &[(i64, f32)]| i64::midpoint(of[0].0, of[of.len() - 1].0);
    let mut points: Vec<_> = steps.map(|of| (middle(of), average(of))).collect();
    points.pop();
    let last = samples.partition_point(|(at, _)| newest - at >= RECENT_STEP);
    points.push((newest, average(&samples[last..])));
    points
}

/// The line of a [`sparkline`] from its right end, where the newest sample is.
fn trail(samples: &[(i64, f32)], height: f32) -> Vec<[f32; 2]> {
    let newest = samples.last().map_or(0, |(at, _)| *at);
    let top = samples.iter().map(|(_, v)| *v).fold(20.0, f32::max) * 1.2;
    let y = |v: f32| (1.0 - v / top) * (height - 2.0) + 1.0;
    let x = |at: i64| TRAIL * (1.0 - (newest - at) as f32 / RECENT as f32);
    let mut line: Vec<[f32; 2]> = Vec::new();
    for &(at, v) in samples.iter().rev() {
        let (to, from) = ([x(at), y(v)], line.last().copied());
        if to[0] >= 0.0 {
            line.push(to);
            continue;
        }
        // This one is older than the chart is long, so the line begins where it comes in.
        if let Some(from) = from.filter(|from| from[0] > 0.0) {
            line.push([0.0, to[1] + (from[1] - to[1]) * -to[0] / (from[0] - to[0])]);
        }
        break;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However it runs, it stays where it was, and what is straight has no joints.
    #[test]
    fn a_line_is_drawn_with_few_joints() {
        let of = |y: fn(f32) -> f32| (0..288).map(|i| [i as f32 * 2.5, y(i as f32)]).collect::<Vec<_>>();
        for (line, most) in [
            (of(|_| 20.0), 2),
            (of(|x| x * 0.2), 2),
            (of(|x| 40.0 + 10.0 * (x / 60.0).sin()), 40),
            // Every other one a little higher, as readings are.
            (of(|x| 40.0 + 10.0 * (x / 60.0).sin() + (x % 2.0) * 0.2), 60),
            (of(|x| if x == 100.0 { 1.0 } else { 60.0 }), 5),
            (of(|x| (x * 37.0) % 70.0), 288),
        ] {
            let few = straightened(&line);
            assert!(few.len() <= most, "{} of {most}", few.len());
            assert_eq!((few[0], few[few.len() - 1]), (line[0], line[287]));
            for [x, y] in line {
                let at = few.partition_point(|to| to[0] < x).max(1);
                let [[ax, ay], [bx, by]] = [few[at - 1], few[at]];
                let drawn = ay + (by - ay) * (x - ax) / (bx - ax);
                assert!((drawn - y).abs() <= 0.31, "at {x}: {drawn} for {y}");
            }
        }
        assert_eq!(straightened(&[]), [[0.0; 2]; 0]);
        assert_eq!(straightened(&[[1.0, 2.0]]), [[1.0, 2.0]]);
        // At one time, as at the edge.
        assert_eq!(straightened(&[[1.0, 2.0], [1.0, 9.0], [5.0, 9.0]]), [[1.0, 2.0], [1.0, 9.0], [5.0, 9.0]]);
    }

    /// However old the oldest samples are, down to exactly as old as the chart is long.
    #[test]
    fn a_small_chart_stays_in_its_place() {
        for shift in (500..=10_000).step_by(500) {
            let mut samples: Vec<_> = (0..=14).map(|i| (i * 10_000, (i * 7 % 40) as f32)).collect();
            samples.push((140_000 + shift, 20.0));
            let line = trail(&samples, 30.0);
            let within = |[x, y]: &[f32; 2]| (0.0..=TRAIL).contains(x) && (0.0..=30.0).contains(y);
            assert!(line.iter().all(within), "{shift}: {line:?}");
            assert!(line.is_sorted_by(|a, b| a[0] > b[0]), "{shift}: {line:?}");
            assert_eq!((line[0][0], line[line.len() - 1][0]), (TRAIL, 0.0), "{shift}");
        }
    }

    /// What was read each second is as calm as what was read every ten before.
    #[test]
    fn a_small_chart_is_as_smooth_at_its_end() {
        let mut samples: Vec<_> = (0..6).map(|i| (i * RECENT_STEP + 5000, 30.0)).collect();
        // It goes up and down all the time, by 30 on average.
        samples.extend((60..95).map(|i| (i * 1000, if i % 2 == 0 { 5.0 } else { 55.0 })));
        let points = evened(&samples);
        assert_eq!(points.len(), 6 + 3 + 1);
        assert_eq!(points.last().unwrap().0, 94_000, "it goes on to the newest");
        assert!(points.iter().all(|(_, v)| (v - 30.0).abs() < 0.1), "{points:?}");
        assert!(points.is_sorted_by(|a, b| a.0 < b.0), "{points:?}");

        // Only the end moves while a step goes on.
        samples.push((95_000, 90.0));
        assert_eq!(evened(&samples)[..9], points[..9]);
        assert!(evened(&[]).is_empty());
        assert_eq!(evened(&[(7, 4.0)]), [(7, 4.0)]);
    }
}

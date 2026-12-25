//! Drawing the lines of a chart.

use super::scale::height_of;
use super::{HEIGHT, W};
use crate::metrics::History;
use crate::ui::kit::straightened;

/// The average as a line. A lone one also has the highest as a faint fill. The time axis is what
/// was asked for, so a time without readings stays empty.
pub(super) fn draw(
    mut shape: rune::shape::Shape,
    history: &History,
    points: &[[f64; 4]],
    top: f64,
    color: rune::Color,
    filled: bool,
) -> rune::shape::Shape {
    let span = (history.to - history.from).max(1) as f64;
    let step = history.step_ms as f64;
    let x = |at: f64| ((at - history.from as f64) / span).clamp(0.0, 1.0) as f32 * W;
    let y = |v: f64| height_of(v, top);
    for run in points.chunk_by(|a, b| b[0] - a[0] <= step * 1.5) {
        let last = run[run.len() - 1];
        // Each point stands for the step that begins there.
        let line = |of: fn(&[f64; 4]) -> f64| {
            let mut line: Vec<[f32; 2]> = run.iter().map(|q| [x(q[0]), y(of(q))]).collect();
            line.push([x(last[0] + step), y(of(&last))]);
            straightened(&line)
        };
        if filled {
            for strip in strips(&line(|q| q[3])) {
                shape = shape.fill(strip, color.alpha(0.14));
            }
        }
        shape = shape.stroke(line(|q| q[1]), if filled { 1.5 } else { 2.0 }, color);
    }
    shape
}

/// The area below a line, in strips beside each other. Rune cuts an area into triangles again in every
/// frame in which anything in the window moves, and that time grows much faster than the points do.
pub(super) fn strips(line: &[[f32; 2]]) -> impl Iterator<Item = Vec<[f32; 2]>> {
    const SEGMENTS: usize = 8;
    (0..line.len().saturating_sub(1)).step_by(SEGMENTS).map(|from| {
        // The last point of one is the first of the next.
        let mut strip = line[from..(from + SEGMENTS + 1).min(line.len())].to_vec();
        strip.extend([[strip[strip.len() - 1][0], HEIGHT], [strip[0][0], HEIGHT]]);
        strip
    })
}

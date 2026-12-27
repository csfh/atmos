//! Drawing the lines of a chart.

use atmos_protocol::view::{Line, Plot, Sample};
use rune::Color;
use rune::shape::Shape;

use super::straightened::straightened;
use super::{HEIGHT, WIDTH, height_of};

/// The average as a line. A `lone` one also has the highest as a faint fill. The time axis is what was asked for, so a
/// time without readings stays empty.
pub(super) fn draw(mut shape: Shape, plot: &Plot, line: &Line, color: Color, lone: bool) -> Shape {
    let span = (plot.to - plot.from).max(1) as f64;
    let x = |at: i64| ((at - plot.from) as f64 / span).clamp(0.0, 1.0) as f32 * WIDTH;
    let y = |v: f64| height_of(v, plot.top);
    for run in line.points.chunk_by(|a, b| (b.at - a.at) * 2 <= plot.step * 3) {
        let Some(last) = run.last() else { continue };
        // Each point stands for the step that begins there.
        let through = |of: fn(&Sample) -> f64| {
            let mut line: Vec<[f32; 2]> = run.iter().map(|point| [x(point.at), y(of(point))]).collect();
            line.push([x(last.at + plot.step), y(of(last))]);
            straightened(&line)
        };
        if lone {
            for strip in strips(&through(|point| point.highest)) {
                shape = shape.fill(strip, color.alpha(0.14));
            }
        }
        shape = shape.stroke(through(|point| point.average), if lone { 1.5 } else { 2.0 }, color);
    }
    shape
}

/// The area below a line, in strips beside each other. Rune cuts an area into triangles again in every
/// frame in which anything in the window moves, and that time grows much faster than the points do.
fn strips(line: &[[f32; 2]]) -> impl Iterator<Item = Vec<[f32; 2]>> {
    const SEGMENTS: usize = 8;
    (0..line.len().saturating_sub(1)).step_by(SEGMENTS).map(|from| {
        // The last point of one is the first of the next.
        let mut strip = line[from..(from + SEGMENTS + 1).min(line.len())].to_vec();
        strip.extend([[strip[strip.len() - 1][0], HEIGHT], [strip[0][0], HEIGHT]]);
        strip
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They meet without a gap, and none has more than a few points.
    #[test]
    fn the_strips_make_up_the_whole_area() {
        for points in [2, 8, 9, 10, 17, 288] {
            let line: Vec<[f32; 2]> = (0..points).map(|i| [i as f32, (i % 7) as f32]).collect();
            let strips: Vec<_> = strips(&line).collect();
            let tops: Vec<_> = strips.iter().map(|strip| &strip[..strip.len() - 2]).collect();
            assert!(tops.iter().all(|top| (2..=9).contains(&top.len())), "{points}");
            assert!(tops.windows(2).all(|two| two[0].last() == two[1].first()), "{points}");
            let again: Vec<_> = tops.iter().flat_map(|top| &top[1..]).copied().collect();
            assert_eq!((tops[0][0], &again[..]), (line[0], &line[1..]));
            for (strip, top) in strips.iter().zip(&tops) {
                assert_eq!(strip[top.len()..], [[top[top.len() - 1][0], HEIGHT], [top[0][0], HEIGHT]]);
            }
        }
        assert_eq!(strips(&[[0.0, 0.0]]).count(), 0);
    }
}

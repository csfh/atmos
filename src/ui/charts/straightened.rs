//! Leaving out the points of a line that hardly bend it.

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
}

//! A small line of how something went lately.

use atmos_protocol::view::Recent;
use rune::{El, el};

use crate::theme::Paint;

/// How wide the line is before it is stretched to its place.
const TRAIL: f32 = 300.0;

/// The line over a faint fill. The newest is at the right.
pub fn sparkline(p: Paint, of: &Recent, height: f32) -> El {
    let ground = el().key("ground").absolute(0.0, height - 1.0).w_full().h(1.0).fill(p.t.control_track).a11y_hidden();
    let frame = el().key("sparkline").role("image").label(&*of.label).w_full().h(height).child(ground);
    let Some(last) = of.line.last() else { return frame };
    let at = |[x, y]: &[f64; 2]| [*x as f32 * TRAIL, (1.0 - *y as f32) * (height - 2.0) + 1.0];
    let line: Vec<_> = of.line.iter().map(at).collect();
    let mut area = line.clone();
    area.extend([[at(last)[0], height], [TRAIL, height]]);
    let shape = rune::shape::Shape::new().view_box(TRAIL, height);
    frame.shape(shape.fill(area, p.accent.alpha(0.12)).stroke(line, 1.5, p.accent))
}

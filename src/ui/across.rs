//! A window that is narrower than a page needs. A tiling desktop makes one as small as it likes, whatever the
//! least size that it was told. The page is then laid out as wide as it needs, and scrolls sideways beside the
//! sidebar.

use std::cell::Cell;
use std::rc::Rc;

use rune::live::Live;
use rune::{Drag, El, Phase, ScrollPos, Tx, el};

use crate::theme::Paint;

/// The key of what scrolls.
pub const KEY: &str = "across";
/// How thick the bar is, and how far from the edges of the window.
const THICK: f32 = 6.0;
const EDGE: f32 = 2.0;
/// The shortest that it gets.
const SHORT: f32 = 24.0;

/// How far the page is scrolled sideways, which the view keeps current without being built again.
pub struct Across {
    at: Rc<Cell<Option<ScrollPos>>>,
    thumb: Live<[f32; 4]>,
}

impl Default for Across {
    fn default() -> Across {
        Across { at: Rc::default(), thumb: Live::new([0.0; 4]) }
    }
}

/// Where the thumb starts and how long it is, and how far it can go.
fn thumb(at: &ScrollPos) -> (f32, f32, f32) {
    let (view, most) = (at.viewport[0], at.max[0].max(1.0));
    let track = (view - 2.0 * EDGE).max(0.0);
    let long = (track * view / (view + most)).max(SHORT).min(track);
    let free = track - long;
    (EDGE + free * (at.offset[0] / most).clamp(0.0, 1.0), long, free)
}

impl Across {
    /// What holds the page beside a sidebar that takes `left`, and scrolls it if it is to be this `wide`, for
    /// which there is no room.
    pub fn holds(&self, page: El, left: f32, wide: Option<f32>) -> El {
        let place = el().key(KEY).grow(1.0).min_w(0.0).h_full();
        // In what scrolls sideways the full width would be that of its longest line.
        let Some(wide) = wide else { return place.child(page.w_full()) };
        let (kept, drawn) = (self.at.clone(), self.thumb.clone());
        place.scroll_x().child(page.w(wide)).on_scroll_offset(move |at| {
            let (from, long, _) = thumb(&at);
            drawn.snap([left + from, at.viewport[1] - EDGE - THICK, long, THICK]);
            kept.set(Some(at));
        })
    }

    /// The bar over the lower edge of the page. It is there for as long as something is out of sight: a mouse has no other
    /// way there but its wheel with Shift, which nobody would think of.
    pub fn bar(&self, p: Paint) -> El {
        let kept = self.at.clone();
        let [fill, held] = p.scroll_bar;
        el().key("across-bar")
            .absolute(0.0, 0.0)
            .live_rect(&self.thumb)
            .radius(THICK / 2.0)
            .fill(fill)
            .hover(held)
            .press(held)
            // Rune already tells assistive technology of what it scrolls.
            .a11y_hidden()
            .on_drag_any(move |drag: &mut Drag, tx: &mut Tx| {
                tx.live_only();
                let Some(at) = kept.get() else { return };
                match drag.phase {
                    Phase::Down => drag.data = at.offset[0],
                    Phase::Move => {
                        let (_, _, free) = thumb(&at);
                        let to = drag.data + drag.dx * at.max[0] / free.max(1.0);
                        tx.scroll_to_instant(KEY, to.clamp(0.0, at.max[0]), 0.0);
                    }
                    Phase::Up => {}
                }
            })
    }
}

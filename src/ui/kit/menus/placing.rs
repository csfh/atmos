//! Where a menu opens.

use rune::Side;

use super::MENU_GAP;
use crate::ui::kit::Ui;

/// Below the trigger, unless a menu this high only fits above it, or fits neither way and has
/// more room there.
pub(super) fn menu_side(u: &Ui, trigger: &str, height: f32) -> (Side, f32) {
    let [_, top, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, f32::MAX]);
    let side = u.cx.window_layout_with(trigger, move |[_, y, _, h]| {
        let y = y - top;
        let (above, below) = (y - MENU_GAP - 8.0, window - 8.0 - (y + h + MENU_GAP));
        let up = below < height && (above >= height || above > below);
        if up { (Side::Top, above) } else { (Side::Bottom, below) }
    });
    side.unwrap_or((Side::Bottom, height))
}

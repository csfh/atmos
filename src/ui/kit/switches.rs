//! Switches.

use rune::tok::motion;
use rune::{El, el};

use super::{CLEAR, Pressed, Ringed, SWITCH};
use crate::state::AppState;
use crate::theme::Paint;

/// The look of a switch. What holds it, `key`, is what is pressed, but the focus ring is here.
pub fn toggle_switch(p: Paint, key: &str, on: bool) -> El {
    let ((w, h), knob) = (SWITCH, 17.0);
    let inset = (h - knob) / 2.0;
    el().key("switch")
        .size(w, h)
        .radius(h / 2.0)
        .fill(if on { p.accent } else { p.t.control_off })
        .motion(motion::SNAPPY)
        // Also around one that is off, so that it doesn't jump as that is flipped.
        .ringed_at(CLEAR, p, key)
        .a11y_hidden()
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute(if on { w - knob - inset } else { inset }, inset)
                .radius(knob / 2.0)
                .fill(if on { p.knob_on } else { p.t.knob })
                .shadow(1.0, 2.0, p.t.knob_shadow),
        )
}

/// Makes `e` the thing that is pressed to flip something.
pub fn switchable(e: El, p: Paint, label: &str, on: bool, flip: impl Fn(&mut AppState) + 'static) -> El {
    e.role("switch").label(label).checked(on).focusable(true).hover(p.t.hover).press(p.t.press).pressed(flip)
}

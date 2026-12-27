//! What is wrong with what was typed.

use rune::El;

use crate::theme::{Paint, type_};
use crate::ui::kit::{edged, prose};

pub(super) fn problem(p: Paint, what: &str) -> El {
    prose(p, what).key("problem").font(type_::HINT).color(p.danger).wrap_anywhere()
}

/// The box of a field with something wrong. Only the one that is typed in has the ring, as elsewhere,
/// or several of them would all look typed in.
pub(super) fn wrong(p: Paint, field: El, focused: bool) -> El {
    edged(p, field, p.danger, p.danger_fill, focused)
}

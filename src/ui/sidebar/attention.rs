//! That something on a page needs attention, beside its name.

use atmos_protocol::view::Attention;
use rune::{El, el, row, text};

use crate::theme::{Paint, type_};

/// How many things do, beside the name of the page that lists them.
pub(in crate::ui) fn trouble_count(p: Paint, count: i64) -> El {
    text(count.to_string()).key("count").font(type_::CAPTION).color(p.danger).a11y_hidden()
}

/// The same at the end of a line.
pub(super) fn count_at_end(p: Paint, of: &Attention) -> El {
    row().key("trouble").grow(1.0).justify_end().a11y_hidden().child(trouble_count(p, of.count))
}

/// A dot at the corner of an icon, with a rim that sets it off. It isn't named as the number is, or it would turn into
/// that as the window gets wider: a red bar on the way.
pub(super) fn dot(p: Paint) -> El {
    let dot = el().key("trouble-dot").size(9.0, 9.0).absolute(27.0, 6.0).radius(4.5);
    dot.fill(p.danger).border(1.5, p.sidebar).a11y_hidden()
}

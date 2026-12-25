//! Rows that only say something.

use rune::tok::space;
use rune::{El, icon, row, text};

use crate::theme::{Paint, radius, type_};
use crate::ui::icons;
use crate::ui::kit::ROW_PAD;
use crate::ui::kit::words::prose;

/// Above and below a row that only says something: as much as a [`TALL_ROW`] has around its two lines.
pub const NOTE_PAD: f32 = 10.0;

/// A line under a section's rows.
pub fn note_row(p: Paint, key: &str, note: &str) -> El {
    row().key(key).w_full().px(ROW_PAD).py(NOTE_PAD).radius(p.corner(radius::CONTROL)).child(
        prose(p, note).key("note").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().grow(1.0).min_w(0.0),
    )
}

/// A line that says that all is well.
pub fn good_row(p: Paint, key: &str, note: &str) -> El {
    let check = icon(&icons::CHECK, 16.0).color(p.ok).key("check").a11y_hidden();
    let said = text(note).key("note").font(type_::HINT).color(p.t.text);
    let line = row().key(key).w_full().px(ROW_PAD).py(NOTE_PAD).gap(space::S2).center_y();
    line.radius(p.corner(radius::CONTROL)).child(check).child(said)
}

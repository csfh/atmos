//! How high rows are.

use rune::tok::space;

use super::NAME;
use crate::theme::type_;
use crate::ui::kit::name_beside;
use crate::ui::kit::words::together;

/// How high a row is, with and without a line under its name.
pub const TALL_ROW: f32 = 56.0;
pub const LOW_ROW: f32 = 44.0;

/// How high a [`setting_row`] is that says all of this beside a control this wide, on a page this wide.
pub fn explained_height(page: f32, label: &str, hint: &str, control: f32) -> f32 {
    let room = name_beside(page, control).max(NAME);
    let anywhere = rune::text::RichLayoutOptions::new().wrap_anywhere();
    let high = |words: &str, font| rune::text::measure_with(&together(words), &[], font, Some(room), anywhere).1;
    let name = high(label, type_::STRONG);
    if hint.is_empty() {
        return LOW_ROW.max(name + 2.0 * LOW_PAD);
    }
    TALL_ROW.max(name + LABEL_GAP + high(hint, type_::HINT) + 2.0 * space::S2)
}

/// Above and below a name alone, and between a name and the line under it.
pub(super) const LOW_PAD: f32 = 3.0;
pub(super) const LABEL_GAP: f32 = 2.0;

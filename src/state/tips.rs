//! Tooltips.

use std::cell::Cell;

/// The tooltips.
#[derive(Default)]
pub struct Tips {
    /// What the pointer rests on that a tooltip can say more about, by its key.
    pub on: Option<String>,
    /// Whether there is one. Of a text it shows only if that is cut off.
    pub shown: Cell<bool>,
    /// What the pointer has just left whose tooltip showed, by its key, and until when the next one comes
    /// at once, on Rune's clock. The next frame sets that.
    pub left: Option<(String, Option<f64>)>,
}

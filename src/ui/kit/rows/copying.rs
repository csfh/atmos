//! Copying the value of a row.

use std::time::Duration;

use rune::tok::space;
use rune::{El, Side, Tx, icon, row};

use super::progress::Progress;
use super::values::{value_box, value_text};
use super::words_row;
use crate::state::AppState;
use crate::ui::icons;
use crate::ui::kit::buttons::Pressed;
use crate::ui::kit::editing::{copied_value, copyable};
use crate::ui::kit::tips::{TIP_DELAY, tipped};
use crate::ui::kit::words::mid_sentence;
use crate::ui::kit::{Ringed, Ui};

/// The button that copies the value of this row, for whoever hears it.
pub(super) fn copy_of(u: &Ui, key: &str, label: &str, hint: &str, value: &str) -> El {
    copy_button(u, key, [&format!("Copy {}", mid_sentence(label)), &format!("{label} copied")], hint, (value, false))
}

/// How long a password or key can be pasted after it was copied, as long as Omarchy keeps a code from a notification.
const KEPT: Duration = Duration::from_secs(60);

/// Copies what may be a password or key. The history of the clipboard leaves it out, and unless something else was
/// copied by then it is taken off the clipboard.
pub(crate) fn copy_hidden(value: &str, tx: &mut Tx) {
    tx.copy_secret(value, KEPT);
}

/// A button that copies `value`, which may be one to hide, and what it is called before and after that.
pub fn copy_button(u: &Ui, key: &str, [before, after]: [&str; 2], hint: &str, (value, hides): (&str, bool)) -> El {
    let p = u.p;
    let own = format!("{key} copy");
    let done = u.s.copied.as_ref().is_some_and(|(of, _)| *of == own);
    let (glyph, color) = if done { (&icons::CHECK, p.ok) } else { (&icons::COPY, p.t.text_secondary) };
    let glyph = icon(glyph, 14.0).key(if done { "done" } else { "icon" }).color(color).a11y_hidden();
    let button = row()
        .key(own.clone())
        .size(24.0, 24.0)
        .center()
        .radius(p.corner(6.0))
        .role("button")
        .label(if done { after } else { before })
        .description(Progress::default().about(hint))
        .focusable(true)
        .ringed(p, &own)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed_tx({
            let (own, value) = (own.clone(), value.to_string());
            move |s: &mut AppState, tx: &mut Tx| {
                if hides {
                    copy_hidden(&value, tx)
                } else {
                    tx.copy(value.clone())
                }
                s.copied = Some((own.clone(), None));
            }
        })
        .child(if done { glyph } else { glyph.group_color(p.t.text) });
    let says = match done {
        true if hides => "Copied for 1 minute",
        true => "Copied",
        false => "Copy",
    };
    tipped(u, button, &own, says, (Side::Top, TIP_DELAY))
}

/// `value_row` for what is of use elsewhere, with a button to copy it. The button comes first, so
/// that the values of all rows end at the same edge.
pub fn copied_row(u: &Ui, key: &str, label: &str, hint: &str, value: &str) -> El {
    let p = u.p;
    let button = copy_of(u, key, label, hint, value);
    let words = copyable(p, &format!("{key} value"), value, value_text(u, key, (value, ""), true, ""));
    let words = value_box(words).max_w(350.0);
    let control = row().key("control").gap(space::S1).center_y().min_w(0.0).shrink().instant_changes();
    let control = control.child(button).child(words);
    copied_value(u, key, "Copy value", value, words_row(p, key, label, hint, &Progress::default(), control))
}

/// Its icon ends where the values of other rows do.
pub const COPY_EDGE: f32 = -5.0;

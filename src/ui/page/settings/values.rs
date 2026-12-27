//! What can only be read, or isn't there.

use atmos_protocol::view::Item;
use rune::El;

use super::super::buttons::press;
use crate::ui::kit::{Progress, Ui, Weight, absent_row, copied_row, list_row, setting_row, value_row};

/// What can't be changed.
pub(super) fn value(u: &Ui, item: &Item) -> El {
    let (key, label, value) = (&*item.key, &*item.label, &*item.value);
    if item.whole && !value.is_empty() {
        return list_row(u, key, label, Some(value), &item.copying);
    }
    if !item.copies.is_empty() {
        return copied_row(u, key, label, &item.hint, value, &item.copying);
    }
    value_row(u, key, label, &item.hint, (value, true), item.meter.as_ref())
}

/// A setting that has no value for now.
pub(super) fn absent(u: &Ui, item: &Item) -> El {
    let (key, label, hint) = (&*item.key, &*item.label, &*item.hint);
    if !item.value.is_empty() {
        return value_row(u, key, label, hint, (&item.value, false), None);
    }
    // One whose service isn't running, with what starts that.
    if let Some(start) = item.buttons.first() {
        let progress = Progress::of(u, item.keys());
        let control = press(u, &format!("{key} start"), label, start, Weight::Plain);
        return setting_row(u.p, key, label, hint, &progress, control.description(progress.about(hint)));
    }
    absent_row(u, key, label, hint)
}

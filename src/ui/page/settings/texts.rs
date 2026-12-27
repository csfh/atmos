//! A value with the buttons that change it, as far as there are any now.

use atmos_metrics::view::Item;
use rune::tok::space;
use rune::{El, row};

use super::super::avatar::avatar;
use super::super::buttons::press;
use crate::ui::kit::{
    Progress, Ui, Weight, copied_value, folder_row, setting_row, value_box, value_text, words_row,
};

pub(super) fn with_buttons(u: &Ui, item: &Item) -> El {
    let (p, key, label) = (u.p, &*item.key, &*item.label);
    let progress = Progress::of(u, item.keys());
    let mut control = row().key("control").gap(space::S3).center_y().min_w(0.0).shrink().instant_changes();
    let mut hint = &*item.hint;
    if let Some(file) = &item.picture {
        let (picture, hidden) = avatar(u, file);
        control = control.child(picture);
        if hidden {
            hint = "No preview for this picture.";
        }
    } else if !item.value.is_empty() && !item.whole {
        control = control.child(value_box(value_text(u, key, (&item.value, ""), true, "")).max_w(260.0));
    }
    let buttons = item.buttons.iter().enumerate().map(|(i, b)| {
        press(u, &format!("{key} button {i}"), label, b, Weight::Plain).description(progress.about(hint))
    });
    let control = control.children(buttons);
    if item.copies.is_empty() {
        let row = setting_row(p, key, label, hint, &progress, control);
        return if item.alert { row.fill(p.warn_wash()) } else { row };
    }
    let row = match item.whole {
        true => folder_row(u, key, label, Some(&item.value), &progress, control),
        false => words_row(p, key, label, hint, &progress, control),
    };
    copied_value(u, key, &item.copying, &item.copies, row)
}

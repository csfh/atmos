//! The row of a setting or a reading.

mod choices;
mod levels;
mod texts;
mod values;

use atmos_protocol::view::Item;
use rune::{El, el};

use crate::state::AppState;
use crate::ui::kit::{Progress, Ui, absent_row, folder_row, list_row, skeleton_row, switch_row};
use choices::choice;
use levels::level;
use texts::with_buttons;
use values::{absent, value};

/// A setting with the control for its kind, or its value when it can't be changed.
pub fn setting(u: &Ui, item: &Item) -> El {
    if item.reading {
        return unread(u, item);
    }
    if item.absent {
        return absent(u, item);
    }
    if let Some(switch) = &item.switch {
        let (on, _) = u.s.feed.flipped(switch);
        let (progress, switch) = (Progress::of(u, item.keys()), switch.clone());
        let flip = move |s: &mut AppState| s.flip(&switch);
        return switch_row(u, &item.key, &item.label, &item.hint, &progress, on, flip);
    }
    match (&item.slide, &item.pick) {
        (Some(slide), _) => level(u, item, slide),
        (_, Some(pick)) => choice(u, item, pick),
        _ if item.buttons.is_empty() => value(u, item),
        _ => with_buttons(u, item),
    }
}

/// One that is still being read.
fn unread(u: &Ui, item: &Item) -> El {
    let (key, label) = (&item.key, &item.label);
    if u.s.alone() {
        // A banner over the page tells why.
        return absent_row(u, key, label, "Couldn't be read.");
    }
    match &*item.soon {
        "folder" => folder_row(u, key, label, None, &Progress::default(), el().key("none")),
        _ if item.whole => list_row(u, key, label, None, ""),
        _ => skeleton_row(u, item),
    }
}

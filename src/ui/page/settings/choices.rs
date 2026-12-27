//! A setting with a few choices beside each other, or many in a menu.

use atmos_protocol::view::{Item, Pick, Place};
use rune::El;

use crate::state::AppState;
use crate::theme::laid;
use crate::ui::kit::{Progress, Ui, picker, segmented, setting_row, side_by_side};

pub(super) fn choice(u: &Ui, item: &Item, pick: &Pick) -> El {
    let (p, key, label) = (u.p, &*item.key, &*item.label);
    let progress = Progress::of(u, item.keys());
    let control = if side_by_side(u, pick) {
        let of = pick.clone();
        let choose = move |s: &mut AppState, value: &str| s.pick(&of, value);
        // As on the card, or the chosen one would sink into it where the row is marked.
        segmented(p, key, label, &pick.options, u.s.feed.picked(pick), u.control_width(), choose)
            .fill(laid(p.t.control_track, p.t.card))
    } else {
        picker(u, key, label, pick, &Place { key: key.into(), ..Place::default() })
    };
    let control = u.needs_service(key, control.description(progress.about(&item.hint)));
    setting_row(p, key, label, &item.hint, &progress.beside(u, u.control_width()), control)
}

//! The buttons at the foot of a dialog.

use rune::tok::space;
use rune::{El, el, row};

use super::{AROUND, PAD};
use crate::state::{AppState, Dialog};
use crate::theme::type_;
use crate::ui::kit::{Pressed, Ui, Weight, button, working};

/// The key of the button that closes a dialog and does nothing. One without fields opens with the focus on it.
pub const CANCEL: &str = "dialog-cancel";

pub(super) fn buttons(u: &Ui, dialog: &Dialog) -> El {
    let (p, busy) = (u.p, dialog.is_sent());
    let weight = if dialog.asks.danger { Weight::Danger } else { Weight::Strong };
    // What is typed may have it do something else.
    let checked = u.s.checked().map(|said| said.button.as_str()).filter(|says| !says.is_empty());
    let accept = checked.unwrap_or(&dialog.asks.button);
    row()
        .key("buttons")
        .w_full()
        .pl(AROUND)
        .pr(PAD)
        .pb(AROUND)
        .gap(space::S2)
        .justify_end()
        .center_y()
        .children(reset(u, dialog))
        .child(el().key("between").grow(1.0))
        .children(busy.then(|| working(p, "Working…", type_::HINT)))
        .child(button(p, CANCEL, "Cancel", Weight::Plain, true).pressed(AppState::dismiss))
        .child(button(p, "dialog-accept", accept, weight, !busy).pressed(AppState::accept))
}

/// What sets a slider to what it is unless somebody changes it. It is at the other side, as it takes nothing of what
/// was typed.
fn reset(u: &Ui, dialog: &Dialog) -> Option<El> {
    let slide = dialog.slide.as_ref()?;
    let usual = slide.scale.usual.filter(|usual| u.s.feed.level(slide) != Some(*usual))?;
    let does = format!("Reset to default ({})", slide.says(Some(usual)));
    let reset = button(u.p, "dialog-reset", "Reset to default", Weight::Quiet, !dialog.is_sent()).label(does);
    // Its words begin where those above it do.
    Some(reset.ml(-space::S2).pressed(AppState::accept_usual))
}

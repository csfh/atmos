//! How far back the charts go.

use atmos_protocol::view::Pick;
use rune::El;

use crate::state::AppState;
use crate::ui::kit::{Ui, segmented};

pub(super) fn span(u: &Ui, pick: &Pick) -> El {
    const WIDTH: f32 = 179.0;
    let of = pick.clone();
    let choose = move |s: &mut AppState, value: &str| s.look_back(&of, value);
    segmented(u.p, "span", &pick.label, &pick.options, u.s.feed.picked(pick), WIDTH, choose)
}

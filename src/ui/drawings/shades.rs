//! Which of the themes show: all, or only the light or the dark ones.

use atmos_protocol::view::{Choice, Gallery, Offered};
use rune::El;

use super::themes::FIRST;
use crate::state::AppState;
use crate::ui::kit::{Ui, segmented};

const SHADES: [(&str, Option<bool>); 3] = [("All", None), ("Light", Some(false)), ("Dark", Some(true))];

pub(super) fn is_dark(theme: &Choice) -> bool {
    theme.colors.as_ref().is_some_and(|colors| colors.dark)
}

/// Among a few, or where all are alike, there is nothing to choose.
pub fn shades(u: &Ui, key: &str, of: &Gallery) -> Option<El> {
    const WIDTH: f32 = 163.0;
    let useful = if u.awaits(of.reading) {
        // As the last time, so that the heading keeps its height.
        u.s.memory.room(u.s.active_hub, key).is_none_or(|room| room.rows > FIRST.0)
    } else {
        of.choices.len() > FIRST.0 && of.choices.iter().any(is_dark) && !of.choices.iter().all(is_dark)
    };
    let now = SHADES.iter().find(|(_, dark)| *dark == u.s.look.dark_themes).map_or("", |(label, _)| label);
    let options = SHADES.map(|(label, _)| Offered { value: label.into(), label: label.into(), ..Offered::default() });
    let choose = |s: &mut AppState, label: &str| {
        s.look.dark_themes = SHADES.iter().find(|(own, _)| *own == label).and_then(|(_, dark)| *dark);
    };
    useful.then(|| segmented(u.p, "shades", "Themes to show", &options, now, WIDTH, choose))
}

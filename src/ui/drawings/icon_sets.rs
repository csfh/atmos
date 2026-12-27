//! The sets of app icons, each with a few of its icons.

use atmos_protocol::view::{Choice, Gallery};
use rune::tok::space;
use rune::{El, el, row};

use super::choice::choice_cards;
use super::gallery::{cards, gallery, no_choices, no_picture, unread};
use crate::theme::radius;
use crate::ui::icons;
use crate::ui::kit::{ICON, Ui, app_icon};

pub(super) fn icon_sets(u: &Ui, key: &str, of: &Gallery) -> El {
    if u.awaits(of.reading) {
        let last = u.s.memory.room(u.s.active_hub, key).map_or(3, |room| room.rows);
        return unread(u, key, of, (last, usize::MAX), || ground(u));
    }
    if of.choices.is_empty() {
        return no_choices(u.p, of);
    }
    let shown: Vec<_> = of.choices.iter().collect();
    let grid = cards(u, key, of, choice_cards(u, of, &shown, |set| examples(u, set)));
    gallery(u, key, of, (grid, None), None)
}

fn ground(u: &Ui) -> El {
    let ground = row().key("examples").w_full().h(64.0).center().gap(space::S2);
    ground.radius(u.p.corner(radius::CONTROL)).fill(u.p.t.control_track)
}

fn examples(u: &Ui, set: &Choice) -> El {
    let place = |i: usize| el().key(format!("example-{i}")).size(ICON, ICON).a11y_hidden();
    let icons = set.icons.iter().enumerate().filter_map(|(i, file)| app_icon(u.s, file, place(i)));
    let icons: Vec<_> = icons.collect();
    // They come a moment later, or can't be drawn.
    let plain = (icons.is_empty() && !u.awaits(set.waits)).then(|| no_picture(u.p, &icons::APPLICATIONS));
    ground(u).children(icons).children(plain)
}

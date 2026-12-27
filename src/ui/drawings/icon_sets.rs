//! The sets of app icons.

use rune::tok::space;
use rune::{El, col, el, row};

use super::choices::{beside_cards, blank_card, choice_card, chooses, choosing, no_picture, removing, returning};
use crate::metrics::{Action, AppearanceIconSetsRow, Call, Metric};
use crate::state::safe;
use crate::theme::radius;
use crate::ui::icons;
use crate::ui::kit::{self, Ui, grid, note_row, prose, rows};
use crate::ui::page::remark;

/// The sets of app icons, each with a few of its icons.
pub(super) fn icon_sets(u: &Ui) -> El {
    const METRIC: Metric = Metric::AppearanceIcons;
    const TABLE: Metric = Metric::AppearanceIconSets;
    let (s, p) = (u.s, u.p);
    let columns = u.columns(3, 2);
    let ground = || {
        let ground = row().key("examples").w_full().h(64.0).center().gap(space::S2);
        ground.radius(p.corner(radius::CONTROL)).fill(p.t.control_track)
    };
    let block = |cards: El| {
        let about = "Original keeps the icons that apps come with. Your own sets are in `~/.config/omarchy/icons`.";
        let hint = beside_cards(p, "about-sets", prose(p, about).key("hint"));
        col().key("icon-sets-block").w_full().gap(space::S3).child(cards).child(hint)
    };
    if u.reading(METRIC) {
        let blank = |i: usize| blank_card(p, format!("icon-set-{i}"), ground());
        let count = s.memory.lists.get(TABLE.name()).map_or(3, |room| room.rows).max(1);
        return block(grid("icon-sets", columns, (0..count).map(blank)));
    }
    let now = s.metrics.text(METRIC).unwrap_or_default();
    let sets = &s.metrics.get(METRIC).options;
    if sets.is_empty() {
        let said = remark(s.metrics.get(METRIC)).unwrap_or("No icon sets".into());
        return rows(p, vec![note_row(p, "no-icon-sets", &said)]);
    }
    let looks = s.metrics.table::<AppearanceIconSetsRow>();
    let keys: Vec<_> = sets.iter().map(|set| format!("icon-set-{}", safe(&set.value))).collect();
    let cards = sets.iter().enumerate().map(|(i, set)| {
        let look = looks.iter().find(|look| look.name == set.value);
        let examples = look.map_or(&[][..], |look| &look.examples);
        let place = |i: usize| el().key(format!("example-{i}")).size(kit::ICON, kit::ICON).a11y_hidden();
        let icons: Vec<_> =
            examples.iter().enumerate().filter_map(|(i, file)| kit::app_icon(s, file, place(i))).collect();
        // They come a moment later, or can't be drawn.
        let plain = (icons.is_empty() && !u.reading(TABLE)).then(|| no_picture(p, &icons::APPLICATIONS));
        let (key, on) = (&keys[i], set.value == now);
        let removal = Call::new(Action::AppearanceRemoveIconSet).with("name", set.value.as_str());
        let work = removing(u, &removal, choosing(u, METRIC, &set.value));
        // The one in use stays.
        let remove = (look.is_some_and(|look| look.own) && !on)
            .then(|| ("The icon set's folder is moved to the trash.".into(), removal));
        let picture = ground().children(icons).children(plain);
        let card = choice_card(u, key, (&set.label, remove), on, picture, work, chooses(METRIC, set.value.clone()));
        returning(u.needs_service(key, card), &keys, i)
    });
    block(grid("icon-sets", columns, cards).role("grid").label("App icons").focus_group())
}

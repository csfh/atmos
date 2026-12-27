//! What an entry is known by before its name is read.

use atmos_protocol::Hub;
use atmos_protocol::view::Mark;
use rune::{El, icon, row};

use crate::theme::radius;
use crate::ui::icons;
use crate::ui::kit::{ICON, Ui, app_icon};

/// The icon of an app, or a drawing of what kind of thing it is.
pub(super) fn mark(u: &Ui, mark: &Mark) -> El {
    let p = u.p;
    let place = row().key("icon").size(ICON, ICON).center().a11y_hidden();
    let mut unlit = None;
    let glyph = match (&*mark.kind, &*mark.of) {
        ("wifi", strength) => {
            unlit = Some(&icons::NETWORK);
            icons::wifi(strength)
        }
        ("app", file) => {
            if let Some(place) = app_icon(u.s, file, place.clone()) {
                return place;
            }
            &icons::APPLICATIONS
        }
        ("page", slug) => Hub::from_slug(slug).map_or(icons::hub(u.s.active_hub), icons::hub),
        ("reach", "open") => &icons::GLOBE,
        ("reach", _) => &icons::DISPLAYS,
        (_, kind) => icons::device(kind).unwrap_or(icons::hub(u.s.active_hub)),
    };
    place
        .radius(p.corner(radius::CONTROL))
        .fill(p.t.control_track)
        // The waves that are missing, so that a weak network looks like one and not like a small icon.
        .children(unlit.map(|all| icon(all, 16.0).key("unlit").absolute(6.0, 6.0).color(p.t.text_secondary.alpha(0.3))))
        .child(icon(glyph, 16.0).key("glyph").color(p.t.text_secondary))
}

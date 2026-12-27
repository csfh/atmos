//! Rows that open another page.

use atmos_protocol::Hub;
use atmos_protocol::view::{Item, Place, Wellness};
use rune::tok::space;
use rune::{El, col, icon, row, text};

use crate::state::AppState;
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{Pressed, ROW_PAD, Ringed, TALL_ROW, Ui, badge, icon_badge, together};

/// The item of a page that opens another.
pub fn link_row(u: &Ui, item: &Item) -> El {
    let to = item.leads.clone().unwrap_or_default();
    let glyph = Hub::from_slug(&to.page).map_or(&icons::HOME, icons::hub);
    leading_row(u, &item.key, to, icon_badge(u.p, glyph, false), [&item.label, &item.hint])
}

/// A row that opens a page, whose icon does something, too.
pub fn page_row(u: &Ui, key: &str, hub: Hub, does: impl FnOnce(El) -> El) -> El {
    let to = Place::from(hub);
    leading_row(u, key, to, does(icon_badge(u.p, icons::hub(hub), false)), [hub.label(), hub.about()])
}

/// Whether anything needs attention. It leads to where that is told.
pub fn wellness_row(u: &Ui, of: &Wellness) -> El {
    let p = u.p;
    let (glyph, color, fill) = match of.wrong {
        Some(true) => (&icons::ALERT, p.danger, p.danger.alpha(0.12)),
        Some(false) => (&icons::CHECK, p.ok, p.ok.alpha(0.12)),
        None => (icons::hub(Hub::Sentinel), p.t.text_secondary, p.t.control_track),
    };
    // Nobody looks while atmosd is gone.
    let unknown = u.s.alone() && of.wrong.is_none();
    let words = if unknown { ["Couldn't check for problems", "Not connected"] } else { [&*of.says, &of.more] };
    leading_row(u, "wellness", Place::from(Hub::Sentinel), badge(p, glyph, color, fill), words)
}

fn leading_row(u: &Ui, key: &str, to: Place, badge: El, [label, hint]: [&str; 2]) -> El {
    let p = u.p;
    let own = key.to_string();
    row()
        .key(key)
        .w_full()
        .min_h(TALL_ROW)
        .px(ROW_PAD)
        .py(space::S2)
        .gap(space::S3)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(label)
        .description(hint)
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed(move |s: &mut AppState| s.lead(&to, &own))
        .child(badge)
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                // The button says both.
                .a11y_hidden()
                .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
                // It wraps, as what is said about a setting does. What Hyprland complains about can be very long.
                .child(
                    text(together(hint)).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap().max_lines(3),
                ),
        )
        .child(icon(&icons::CHEVRON, 16.0).key("chevron").color(p.text_tertiary).a11y_hidden())
}

//! Rows that open another page.

use rune::tok::space;
use rune::{El, col, icon, row, text};

use crate::hub::Hub;
use crate::pages;
use crate::state::AppState;
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{Pressed, ROW_PAD, Ringed, TALL_ROW, Ui, badge, icon_badge, together};

/// A row that opens another page.
pub fn link_row(u: &Ui, hub: Hub) -> El {
    link_row_by(u, hub, |icon| icon)
}

/// One whose icon does something, too.
pub fn link_row_by(u: &Ui, hub: Hub, does: impl FnOnce(El) -> El) -> El {
    leading_row(u, hub, does(icon_badge(u.p, icons::hub(hub), false)), hub.label(), hub.description())
}

/// Whether anything needs attention. It leads to where that is told.
pub fn wellness_row(u: &Ui) -> El {
    let p = u.p;
    let (wrong, what, which) = pages::wellness(u.s);
    let (glyph, color, fill) = match wrong {
        Some(true) => (&icons::ALERT, p.danger, p.danger.alpha(0.12)),
        Some(false) => (&icons::CHECK, p.ok, p.ok.alpha(0.12)),
        None => (icons::hub(Hub::Sentinel), p.t.text_secondary, p.t.control_track),
    };
    leading_row(u, Hub::Sentinel, badge(p, glyph, color, fill), &what, &which)
}

fn leading_row(u: &Ui, hub: Hub, badge: El, label: &str, hint: &str) -> El {
    let p = u.p;
    let key = format!("open-{}", hub.slug());
    row()
        .key(key.clone())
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
        .ringed(p, &key)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed(move |s: &mut AppState| s.lead(&pages::Found::page(hub), &key))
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

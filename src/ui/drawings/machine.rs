//! What this machine is.

use atmos_protocol::view::Device;
use rune::tok::space;
use rune::{El, col, icon, row};

use super::{UNREAD, line, told};
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{Ui, card, told_whole};

pub(super) fn machine(u: &Ui, of: &Device) -> El {
    let p = u.p;
    // Nothing until it is known, or it would show one machine and then another.
    let known = !of.form.is_empty() || !of.model.reading;
    let drawn = known.then(|| icon(icons::form(&of.form), 28.0).key("glyph").color(p.accent_text));
    let glyph = row()
        .key("machine")
        .size(56.0, 56.0)
        .center()
        .radius(p.corner(radius::CARD))
        .fill(p.t.control_track)
        .a11y_hidden()
        .children(drawn);
    // What is in brackets goes on the second line as a whole.
    let model = told(u, &of.model, UNREAD).map(|name| match name.split_once(" (") {
        Some((name, more)) => format!("{name} ({}", more.replace(' ', "\u{a0}")),
        None => name.to_string(),
    });
    let system = match told(u, &of.system, "") {
        None => Some(line(p, "system", None, type_::BODY, p.t.text_secondary, 240.0)),
        Some("") => None,
        Some(whole) => {
            let system = line(p, "system", Some(whole), type_::BODY, p.t.text_secondary, 0.0).truncate();
            Some(told_whole(u, system, "system", whole, type_::BODY))
        }
    };
    let identity = col()
        .key("identity")
        .grow(1.0)
        .min_w(0.0)
        .gap(space::S1)
        .child(line(p, "model", model.as_deref(), type_::HEADING, p.t.text, 180.0).wrap().max_lines(2))
        .children(system);
    // Many names need two lines on a narrow page. The room is there before the name is, or all below would move.
    let hero = row().key("hero").padding(18.0).gap(18.0).center_y().min_h(if u.narrow() { 100.0 } else { 0.0 });
    card(p).key("hero-card").child(hero.child(glyph).child(identity))
}

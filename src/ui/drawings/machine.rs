//! What this machine is.

use rune::tok::space;
use rune::{El, col, icon, row};

use super::{caption, line, shown};
use crate::metrics::Metric;
use crate::pages;
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{Ui, card, told_whole};

// Device

pub(super) fn machine(u: &Ui) -> El {
    let p = u.p;
    // Nothing until it is known, or it would show one machine and then another.
    let form = icons::form(u.s.metrics.text(Metric::HardwareForm).unwrap_or_default());
    let drawn = (!u.reading(Metric::HardwareForm)).then(|| icon(form, 28.0).key("glyph").color(p.accent_text));
    let glyph = row()
        .key("machine")
        .size(56.0, 56.0)
        .center()
        .radius(p.corner(radius::CARD))
        .fill(p.t.control_track)
        .a11y_hidden()
        .children(drawn);
    // What is in brackets goes on the second line as a whole.
    let model =
        caption(u, Metric::HardwareModel, shown(u, Metric::HardwareModel)).map(|name| match name.split_once(" (") {
            Some((name, more)) => format!("{name} ({}", more.replace(' ', "\u{a0}")),
            None => name,
        });
    // As much of it as could be read.
    let known = |metric| u.s.metrics.value(metric).map(|value| pages::write(metric, value));
    let kernel = known(Metric::SystemKernel).map(|kernel| format!("Linux {kernel}"));
    let parts: Vec<_> = known(Metric::SystemHostname).into_iter().chain(kernel).collect();
    let whole = parts.join(" · ");
    let system = match u.reading(Metric::SystemHostname) || u.reading(Metric::SystemKernel) {
        true => Some(line(p, "system", None, type_::BODY, p.t.text_secondary, 240.0)),
        false if parts.is_empty() => None,
        false => {
            let system = line(p, "system", Some(whole.clone()), type_::BODY, p.t.text_secondary, 0.0).truncate();
            Some(told_whole(u, system, "system", &whole, type_::BODY))
        }
    };
    let identity = col()
        .key("identity")
        .grow(1.0)
        .min_w(0.0)
        .gap(space::S1)
        .child(line(p, "model", model, type_::HEADING, p.t.text, 180.0).wrap().max_lines(2))
        .children(system);
    // Many names need two lines on a narrow page. The room is there before the name is, or all below would move.
    let hero = row().key("hero").padding(18.0).gap(18.0).center_y().min_h(if u.narrow() { 100.0 } else { 0.0 });
    card(p).key("hero-card").child(hero.child(glyph).child(identity))
}

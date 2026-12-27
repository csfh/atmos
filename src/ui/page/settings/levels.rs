//! A setting with a slider.

use atmos_protocol::view::{Item, Slide};
use rune::tok::space;
use rune::{El, row};

use crate::state::AppState;
use crate::ui::kit::{
    Pressed, Progress, Ui, absent_row, faint, level_row, said_width, setting_row, slider, still_slider, typed_value,
    value_box, value_text,
};

pub(super) fn level(u: &Ui, item: &Item, slide: &Slide) -> El {
    let (s, p, key, label) = (u.s, u.p, &*item.key, &*item.label);
    let Some(value) = s.feed.level(slide) else { return absent_row(u, key, label, &slide.none) };
    let shown = s.moved(slide).unwrap_or(value);
    let held = s.hand.drag.as_ref().is_some_and(|(of, _)| of.does.key == slide.does.key);
    let said = slide.says(Some(shown));
    let (width, said_wide) = (u.slider_width(), said_width(&slide.scale));
    let control = match item.waits {
        true => still_slider(p, width, slide, shown, &said),
        false => slider(p, width, slide, shown, &said, (held, slide.rests)),
    };
    // It says itself what its value is, and has a key for typing it.
    let value = if item.waits {
        value_text(u, key, (&said, ""), true, "")
    } else {
        let slide = slide.clone();
        typed_value(u, key, &said).pressed(move |s: &mut AppState| s.ask_value(&slide))
    };
    let value = value_box(value.a11y_hidden()).w(said_wide).min_w(said_wide);
    let progress = Progress::of(u, item.keys());
    // The color says it to those who see it.
    let spoken = [&*item.hint, &*slide.why].join(" ");
    let control = control.description(progress.about(spoken.trim()));
    let control = row().key("control").gap(space::S3).center_y().child(control).child(value);
    let control = if item.waits { faint(control) } else { u.needs_service(key, control) };
    let row = setting_row(p, key, label, &item.hint, &progress.beside(u, width + space::S3 + said_wide), control);
    if item.waits { row } else { level_row(u, key, slide, shown, row) }
}

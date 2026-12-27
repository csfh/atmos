//! The slider that an entry has.

use atmos_protocol::view::Slide;
use rune::tok::space;
use rune::{El, row};

use crate::state::AppState;
use crate::ui::kit::{
    Pressed, Progress, Ui, absent_row, item_row, level_row, said_width, setting_row, slider, typed_value, value_box,
};
use crate::ui::page::buttons::mute_button;

/// The row of a slider that each entry of a list has, by the name and the icon of that.
pub(super) fn slide_row(
    u: &Ui,
    key: &str,
    slide: &Slide,
    (name, icon): (&str, Option<El>),
    (about, explained): (&str, Option<&str>),
    progress: &Progress,
) -> El {
    let (s, p) = (u.s, u.p);
    let title = if slide.label.is_empty() { name } else { &slide.label };
    let Some(value) = s.feed.level(slide) else { return absent_row(u, key, title, &slide.none) };
    let shown = s.moved(slide).unwrap_or(value);
    let held = s.hand.drag.as_ref().is_some_and(|(of, _)| of.does.key == slide.does.key);
    let said = slide.says(Some(shown));
    let muted = slide.mute.as_ref().is_some_and(|mute| s.feed.flipped(mute).0);
    let control = slider(p, u.slider_width(), slide, shown, &said, (held, muted));
    let control = control.description(if muted { format!("Muted. {about}") } else { about.to_string() });
    let (asks, wide) = (slide.clone(), said_width(&slide.scale));
    let value = typed_value(u, key, &said).pressed(move |s: &mut AppState| s.ask_value(&asks));
    let value = value_box(value.a11y_hidden()).w(wide).min_w(wide);
    let mute = slide.mute.as_ref().map(|mute| mute_button(u, key, name, mute));
    let control = row().key("control").gap(space::S3).center_y().children(mute).child(control).child(value);
    let control = u.needs_service(key, control);
    let row = match (&*slide.label, explained) {
        ("", Some(explained)) => setting_row(p, key, title, explained, progress, control),
        // It isn't one of our names, and can be of any length.
        ("", None) => item_row(u, key, icon, (title, "", "", ""), "", progress, (control, false)),
        _ => setting_row(p, key, title, "", progress, control),
    };
    level_row(u, key, slide, shown, row)
}

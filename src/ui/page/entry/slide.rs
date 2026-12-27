//! The slider that an entry has.

use rune::tok::space;
use rune::{El, row};

use crate::metrics::{Call, Metric, State};
use crate::pages;
use crate::state::AppState;
use crate::ui::kit::{
    Pressed, Progress, Ui, absent_row, item_row, level_row, said_width, setting_row, skeleton_row, slider, typed_value,
    value_box,
};
use crate::ui::page::buttons::mute_button;

/// The row of a slider that each entry of a list has, by the name and the icon of that.
pub(super) fn slide_row(
    u: &Ui,
    key: &str,
    slide: &pages::Slide,
    (name, icon): (&str, Option<El>),
    (about, explained): (&str, Option<&str>),
    progress: &Progress,
) -> El {
    let (s, p, metric) = (u.s, u.p, slide.lever.metric);
    let Some(value) = slide.value else {
        let table = s.metrics.get(Metric::DisplaysLight);
        if table.state == State::Pending && !s.alone() {
            return skeleton_row(u, metric, slide.label, "");
        }
        return absent_row(u, key, slide.label, slide.none);
    };
    let (title, label) = match slide.label {
        "" => (name, slide.lever.called(name)),
        own => (own, format!("{own}: {name}")),
    };
    let shown = s.moved(&slide.lever).unwrap_or(value);
    let held = s.hand.drag.as_ref().is_some_and(|(of, _)| *of == slide.lever);
    let said = slide.lever.write(shown);
    // As it was asked for, and not only once that is done.
    let mute = slide.mute.as_ref().map(|(on, flip)| match s.metrics.asked(flip).map(Call::turns_on) {
        Some(now) if now != *on => (now, flip.opposite()),
        _ => (*on, flip.clone()),
    });
    let muted = mute.as_ref().is_some_and(|(on, _)| *on);
    let control = slider(p, u.slider_width(), slide.lever.clone(), &label, shown, &said, (held, muted));
    let lever = slide.lever.clone();
    let about_it = label.clone();
    let value = typed_value(u, key, &said).pressed(move |s: &mut AppState| s.ask_value(&lever, &about_it));
    let value = value_box(value.a11y_hidden()).w(said_width(metric)).min_w(said_width(metric));
    let control = control.description(if muted { format!("Muted. {about}") } else { about.to_string() });
    let mute = mute.map(|(on, flip)| u.served(&format!("{key} mute"), mute_button(u, key, name, on, flip)));
    let control = row().key("control").gap(space::S3).center_y().children(mute).child(control).child(value);
    let control = u.needs_service(key, control);
    let row = match slide.label {
        "" if explained.is_some() => setting_row(p, key, title, explained.unwrap_or_default(), progress, control),
        // It isn't one of our names, and can be of any length.
        "" => item_row(u, key, icon, (title, "", "", ""), "", progress, (control, false)),
        _ => setting_row(p, key, title, "", progress, control),
    };
    level_row(u, key, &slide.lever, &label, shown, row)
}

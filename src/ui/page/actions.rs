//! The row of something to do.

use atmos_metrics::view::{Item, Place};
use rune::tok::space;
use rune::{El, row};

use super::buttons::press;
use crate::state::{AppState, safe};
use crate::ui::kit::{
    Pressed, Progress, Ui, Weight, button, picker, setting_row, skeleton, value_box, value_text,
};

pub(super) fn action(u: &Ui, item: &Item) -> El {
    let (key, progress) = (&*item.key, Progress::of(u, item.keys()));
    let control = match &item.pick {
        // A menu in place of a button, for what has to be chosen before it is done.
        Some(pick) => {
            let of = Place { key: key.into(), ..Place::default() };
            Some(u.needs_service(&safe(&format!("{key}-trigger")), picker(u, key, &item.label, pick, &of)))
        }
        None => item.buttons.first().map(|b| press(u, &format!("{key} button"), &item.label, b, Weight::Plain)),
    };
    let control = control.map(|control| control.description(progress.about(&item.hint)));
    let line = row().key("control").gap(space::S3).center_y().children(counted(u, item)).children(control);
    setting_row(u.p, &safe(key), &item.label, &item.hint, &progress, line)
}

/// How much there is for the button to do, which leads to the list of it. Nothing where that can't be told: the
/// page with the list says why.
fn counted(u: &Ui, item: &Item) -> Option<El> {
    if u.awaits(item.reading) {
        return Some(skeleton(u.p, "reading", 72.0, 12.0));
    }
    let told = Some(&*item.count).filter(|told| !told.is_empty())?;
    let Some(home) = item.leads.clone().filter(|home| home.page != u.s.active_hub.slug()) else {
        return Some(value_box(value_text(u, &item.key, (told, ""), true, "")));
    };
    let own = safe(&format!("{} count", item.key));
    let button = button(u.p, &own, told, Weight::Quiet, true).label(format!("Show {told}"));
    // The room to press around it isn't between it and the button that it belongs to.
    Some(button.mr(-u.p.quiet_reach()).pressed(move |s: &mut AppState| s.lead(&home, &own)))
}

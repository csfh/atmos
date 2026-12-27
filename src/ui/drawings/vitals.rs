//! The most important readings, each with a tile.

use atmos_protocol::view::Vital;
use rune::tok::space;
use rune::{El, el};

use super::{UNKNOWN, UNREAD, told};
use crate::theme::type_;
use crate::ui::kit::{TILE_PAD, Ui, grid, meter, sparkline, stat_tile};

const HEIGHT: f32 = 34.0;

pub(super) fn vitals(u: &Ui, all: &[Vital]) -> El {
    const KEYS: [&str; 3] = ["vital-first", "vital-second", "vital-third"];
    let tile = |(key, of): (&'static str, &Vital)| {
        let value = told(u, &of.value, UNKNOWN).map(String::from);
        stat_tile(u, (key, of.leads.clone()), &of.label, value, caption(u, &of.captions), visual(u, of))
    };
    // Without atmosd nobody says what one is about that isn't known yet.
    let known = KEYS.into_iter().zip(all).filter(|(_, of)| !of.label.is_empty() || !u.s.alone());
    grid("vitals", KEYS.len(), known.map(tile))
}

/// The longest of its captions that a tile has room for. There is none while it is read.
fn caption(u: &Ui, captions: &[String]) -> Option<String> {
    let room = (u.page - 2.0 * space::S3) / 3.0 - 2.0 * TILE_PAD;
    let fits = |words: &&String| rune::text::advance(words, type_::CAPTION).ceil() <= room;
    let caption = captions.iter().find(fits).or(captions.last()).cloned();
    caption.or_else(|| u.s.alone().then(|| UNREAD.into()))
}

fn visual(u: &Ui, of: &Vital) -> El {
    if let Some(recent) = &of.recent {
        return sparkline(u.p, recent, HEIGHT);
    }
    match &of.meter {
        Some(level) => el().key("mid").h(HEIGHT).w_full().center_y().child(meter(u, level)),
        None => el().key("nothing").h(HEIGHT),
    }
}

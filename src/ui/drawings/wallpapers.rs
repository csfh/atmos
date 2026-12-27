//! The wallpapers of the theme, in small.

use atmos_protocol::view::{Choice, Gallery};
use rune::{El, el};

use super::choice::choice_cards;
use super::gallery::{cards, gallery, no_choices, no_picture, unread};
use super::in_sight::in_sight;
use crate::feed::Picture;
use crate::state::{WALLPAPERS, safe};
use crate::theme::radius;
use crate::ui::icons;
use crate::ui::kit::{self, Rest, Ui};

pub(super) fn wallpapers(u: &Ui, key: &str, of: &Gallery) -> El {
    let s = u.s;
    if u.awaits(of.reading) {
        let last = s.memory.room(s.active_hub, key).map_or(3, |room| room.rows);
        return unread(u, key, of, (last, WALLPAPERS), || screen(u));
    }
    let all: Vec<_> = of.choices.iter().collect();
    if all.is_empty() {
        return no_choices(u.p, of);
    }
    let is_long = all.len() > WALLPAPERS;
    let shown = if is_long && !s.long.shown.contains_key(key) { in_sight(&all, &used(u, of)) } else { all.clone() };
    let next = all.iter().find(|one| !shown.iter().any(|other| other.key == one.key));
    let next = next.map_or(Rest::Fewer, |next| Rest::More(safe(&next.key)));
    let rest = is_long.then(|| kit::rest(u.p, key, all.len(), "wallpapers", next));
    let grid = cards(u, key, of, choice_cards(u, of, &shown, |one| preview(u, one)));
    gallery(u, key, of, (grid, rest), None)
}

/// Those that were in use while the page is open, the latest first.
fn used<'a>(u: &'a Ui, of: &'a Gallery) -> Vec<&'a str> {
    let mut used: Vec<_> = u.s.look.used_wallpapers.iter().map(String::as_str).collect();
    if let Some(now) = of.choices.iter().find(|one| one.on).filter(|now| !used.contains(&&*now.key)) {
        used.insert(0, &now.key);
        used.truncate(WALLPAPERS);
    }
    used
}

/// As a screen is.
fn screen(u: &Ui) -> El {
    el().key("preview").w_full().aspect_ratio(16.0 / 9.0).radius(u.p.corner(radius::CONTROL))
}

fn preview(u: &Ui, of: &Choice) -> El {
    let (p, screen) = (u.p, screen(u));
    match u.s.feed.picture(&of.picture) {
        Picture::There(image) => {
            screen.pixels_fit(image.pixels(), rune::SurfaceFit::Fill).border(p.hair, p.t.card_border)
        }
        Picture::Coming => screen.fill(p.t.control_track),
        Picture::Missing => screen.fill(p.t.control_track).center().child(no_picture(p, &icons::APPEARANCE)),
    }
}

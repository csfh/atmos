//! The installed themes, each in its own colors.

use atmos_protocol::view::{Call, Choice, Gallery};
use rune::{El, el};

use super::choice::choice_cards;
use super::gallery::{cards, gallery, no_choices, unread};
use super::miniature::miniature;
use super::shades::is_dark;
use crate::feed::Work;
use crate::state::safe;
use crate::theme::radius;
use crate::ui::kit::{self, Rest, Ui};

/// How many show before "Show all": whole rows, whether there are three beside each other or two.
pub(super) const FIRST: (usize, usize) = (9, 8);

/// The one in use comes first. Once another is picked, all stay where they are until the page is left.
pub(super) fn themes(u: &Ui, key: &str, of: &Gallery) -> El {
    let (s, p) = (u.s, u.p);
    let first = u.columns(FIRST.0, FIRST.1);
    if u.awaits(of.reading) {
        // Omarchy comes with more than show at first.
        let last = s.memory.room(s.active_hub, key).map_or(first + 1, |room| room.rows);
        let picture = || el().key("preview").w_full().h(72.0).radius(p.corner(radius::CONTROL));
        return unread(u, key, of, (last, first), picture);
    }
    if of.choices.is_empty() {
        return no_choices(p, of);
    }
    let (all, what) = in_order(u, of);
    let shown = if s.long.shown.contains_key(key) { &all[..] } else { &all[..first.min(all.len())] };
    let grid = cards(u, key, of, choice_cards(u, of, shown, |theme| miniature(u, theme)));
    let rest = (all.len() > first).then(|| {
        // Without a next one all of them show.
        let rest = all.get(shown.len()).map_or(Rest::Fewer, |next| Rest::More(safe(&next.key)));
        kit::rest(p, key, all.len(), what, rest)
    });
    gallery(u, key, of, (grid, rest), untold(u, of, shown))
}

/// Those of the shade that was chosen, and what to call them.
fn in_order<'a>(u: &Ui, of: &'a Gallery) -> (Vec<&'a Choice>, &'static str) {
    let look = &u.s.look;
    let mut all: Vec<_> = of.choices.iter().collect();
    let is_lead = |theme: &&Choice| look.first_theme.as_ref().map_or(theme.on, |lead| theme.key == *lead);
    if let Some(at) = all.iter().position(is_lead).or_else(|| all.iter().position(|theme| theme.on)) {
        all[..=at].rotate_right(1);
    }
    // Not where the choice is gone, as when the last light theme was removed.
    let Some(dark) = look.dark_themes.filter(|dark| all.iter().any(|theme| is_dark(theme) == *dark)) else {
        return (all, "themes");
    };
    all.retain(|theme| is_dark(theme) == dark);
    (all, if dark { "dark themes" } else { "light themes" })
}

/// Why the last choice failed, if the card that was picked doesn't show to tell it.
fn untold<'a>(u: &Ui<'a>, of: &Gallery, shown: &[&Choice]) -> Option<&'a str> {
    let feed = &u.s.feed;
    let is_told = shown.iter().any(|theme| feed.attempt(&Call::set(&of.setting, &*theme.value)).is_some());
    feed.work(&of.setting).and_then(Work::trouble).filter(|_| !is_told)
}

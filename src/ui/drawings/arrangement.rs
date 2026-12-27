//! Where the displays stand, to be dragged.

use atmos_protocol::view::Ground;
use rune::tok::space;
use rune::{El, el, row, text};

use super::ground::Drawing;
use crate::feed::Work;
use crate::theme::{radius, type_};
use crate::ui::kit::{ROW_PAD, Ui, card, skeleton_line, told_whole};

/// The displays as they are, or will be once atmosd has done what was asked for. One alone has nothing to be beside.
pub(super) fn arrangement(u: &Ui, key: &str, of: &Ground) -> Option<El> {
    let (s, p) = (u.s, u.p);
    let ground = el().key("displays-ground").w_full().h(super::ground::HEIGHT).fill(p.t.control_track);
    if u.awaits(of.reading) {
        // Its room, if there were several the last time.
        let several = s.memory.room(s.active_hub, key).is_some_and(|room| room.rows > 1);
        return several.then(|| framed(u, ground, skeleton_line(p, "hint", type_::HINT, 224.0)));
    }
    let shown = s.hand.arranged.as_ref().map_or(&of.displays, |arranged| &arranged.to);
    if shown.len() < 2 {
        return None;
    }
    // One that is dragged farther doesn't cover the words below.
    let ground = ground.clip_rounded(0.0).children(Drawing::new(u, of, shown).screens());
    let hint = match s.feed.work(&of.tells).and_then(Work::trouble) {
        Some(why) => {
            let words = text(why).font(type_::HINT).color(p.danger).truncate();
            told_whole(u, words, "arrangement failed", why, type_::HINT).live_region(rune::LiveRegion::Polite)
        }
        None => text(&*of.hint).font(type_::HINT).color(p.t.text_secondary),
    };
    Some(framed(u, u.needs_service("displays-ground", ground), hint))
}

fn framed(u: &Ui, ground: El, hint: El) -> El {
    let hint = row().key("arrangement-hint").w_full().px(ROW_PAD).py(space::S2).child(hint.key("hint"));
    card(u.p).key("arrangement").clip_rounded(u.p.corner(radius::CARD)).child(ground).child(hint)
}

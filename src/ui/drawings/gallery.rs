//! What all galleries have: something to choose by its looks.

use atmos_metrics::view::Gallery;
use rune::text::Icon;
use rune::tok::space;
use rune::{El, col, icon, row};

use crate::theme::{Paint, radius, type_};
use crate::ui::kit::{CONTROL, Ui, grid, note_row, placeholder, prose, rows, skeleton, skeleton_line};

/// The gallery while it isn't known yet what there is to choose, with a picture as large as those to come. It has as many
/// cards as the `last` time, or as most have, and under them the room for a button if that was more than show at `first`.
pub(super) fn unread(u: &Ui, key: &str, of: &Gallery, (last, first): (usize, usize), picture: impl Fn() -> El) -> El {
    let blank = |i: usize| blank_card(u.p, format!("{key}-{i}"), picture());
    let blanks = grid(key, u.columns(3, 2), (0..first.min(last.max(1))).map(blank));
    let more = || row().key("more").w_full().justify_center().child(skeleton(u.p, "reading", 120.0, CONTROL));
    gallery(u, key, of, (blanks, (last > first).then(more)), None)
}

fn blank_card(p: Paint, key: String, picture: El) -> El {
    let name = skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0);
    let card = col().key(key).padding(6.0).gap(space::S2).radius(p.corner(radius::CARD));
    card.border(p.hair, p.t.card_border).child(placeholder(p, picture)).child(name)
}

/// What stands on a card that has no picture.
pub(super) fn no_picture(p: Paint, glyph: &'static Icon) -> El {
    icon(glyph, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden()
}

/// Why there is nothing to choose.
pub(super) fn no_choices(p: Paint, of: &Gallery) -> El {
    rows(p, vec![note_row(p, "no-choices", &of.none)])
}

/// The cards, with why the last choice `failed` and what else is said about it over them, and under them the button for
/// more and what is said about all of them.
pub(super) fn gallery(
    u: &Ui,
    key: &str,
    of: &Gallery,
    (cards, rest): (El, Option<El>),
    failed: Option<&str>,
) -> El {
    let beside = |key: &str, words: &str| {
        // In line with the names of the cards.
        let words = prose(u.p, words).key("words").font(type_::HINT).color(u.p.t.text_secondary);
        row().key(key).w_full().px(space::S1).child(words.wrap_anywhere().shrink().min_w(0.0))
    };
    let above = (!of.above.is_empty()).then(|| beside("above", &of.above));
    let below = (!of.below.is_empty()).then(|| beside("below", &of.below));
    let block = col().key(format!("{key}-block")).w_full().gap(space::S3);
    let outcome = |why| prose(u.p, why).key("outcome").font(type_::HINT).color(u.p.danger).wrap_anywhere();
    block.children(failed.map(outcome)).children(above).child(cards).children(rest).children(below)
}

/// The cards themselves. Arrow keys press the radios that they come to. Applying a theme on the way to another is too
/// much, so these are cells, which wait for Space.
pub(super) fn cards(u: &Ui, key: &str, of: &Gallery, cards: impl IntoIterator<Item = El>) -> El {
    grid(key, u.columns(3, 2), cards).role("grid").label(&*of.label).focus_group()
}


//! What the menu of something offers to do with it.

use atmos_protocol::Hub;
use atmos_protocol::view::Button;

use crate::state::{Offer, Offering};
use crate::ui::kit::{Ui, star_words};

impl Offer {
    /// Those next to each other that are alike have no line between them.
    pub(super) fn like(&self, other: &Offer) -> bool {
        let kind = |offer: &Offer| match offer {
            Offer::Copy(_) | Offer::CopyHidden(_) => 0,
            Offer::Move(..) | Offer::MoveRow { .. } => 1,
            Offer::Star(_) => 2,
            Offer::Level(..) | Offer::Type(..) => 3,
            Offer::Press(..) | Offer::Lead(..) => 4,
        };
        kind(self) == kind(other)
    }

    /// Whether it takes something away, and is in red as the button of the question that it asks.
    pub(super) fn is_dangerous(&self) -> bool {
        matches!(self, Offer::Press(Button { danger: true, .. }, _))
    }
}

/// What the buttons of a row do around the `rest` of its menu. What takes something away comes last, far from the
/// pointer.
pub fn amid(does: Vec<Offering>, rest: impl IntoIterator<Item = Offering>) -> Vec<Offering> {
    let (last, first): (Vec<_>, Vec<_>) = does.into_iter().partition(|(_, _, offer, _)| offer.is_dangerous());
    first.into_iter().chain(rest).chain(last).collect()
}

/// Copying what something is called, and what else is there of it, with what that is called. The keys copy what is
/// selected, and not a row.
pub fn copies<'a>(all: impl IntoIterator<Item = (&'a str, Offer)>) -> impl Iterator<Item = Offering> {
    let says = |offer: &Offer| match offer {
        Offer::Copy(text) | Offer::CopyHidden(text) => !text.trim().is_empty(),
        _ => false,
    };
    all.into_iter().filter(move |(_, offer)| says(offer)).map(|(does, offer)| (does.into(), "", offer, true))
}

/// Moving a row up or down from its place `at` among so many, by `to`, which says where it goes.
pub fn moves(at: usize, count: usize, can: bool, to: impl Fn(usize) -> Offer) -> [Offering; 2] {
    let one = |does: &str, shortcut, by: isize| {
        let next = at.checked_add_signed(by).filter(|next| *next < count);
        (does.into(), shortcut, to(next.unwrap_or(at)), next.is_some() && can)
    };
    [one("Move up", "Alt+Up", -1), one("Move down", "Alt+Down", 1)]
}

/// A favorite can be moved among the others, or be taken off.
pub fn page_offers(u: &Ui, hub: Hub) -> Vec<Offering> {
    let to = |by| u.s.neighbor(hub, by).is_some();
    vec![
        ("Move up".into(), "Alt+Up", Offer::Move(hub, -1), to(-1)),
        ("Move down".into(), "Alt+Down", Offer::Move(hub, 1), to(1)),
        (star_words(u, hub).into(), "", Offer::Star(hub), true),
    ]
}

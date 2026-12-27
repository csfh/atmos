//! What the menu of something offers to do with it.

use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, State};
use crate::state::{Act, Offer, Offering};
use crate::ui::kit::{Ui, star_words};

/// What the buttons of a row do around the rest of its menu. What takes something away comes last, far from the
/// pointer.
fn amid(acts: Vec<Act>, rest: impl IntoIterator<Item = Offering>) -> Vec<Offering> {
    let (last, first): (Vec<_>, Vec<_>) = acts.into_iter().partition(|act| act.danger);
    let offered = |act: Act| (act.does.clone(), "", Offer::Press(act.clone()), act.can);
    first.into_iter().map(offered).chain(rest).chain(last.into_iter().map(offered)).collect()
}

impl Offer {
    /// Those next to each other that are alike have no line between them.
    pub(super) fn like(&self, other: &Offer) -> bool {
        let kind = |offer: &Offer| match offer {
            Offer::Copy(_) | Offer::CopyHidden(_) => 0,
            Offer::Move(..) | Offer::MoveApp(..) => 1,
            Offer::Star(_) | Offer::Pin(_) => 2,
            Offer::Level(..) | Offer::Type(..) => 3,
            Offer::Press(_) => 4,
        };
        kind(self) == kind(other)
    }
}

/// Lets the name of an entry be copied, and what stands below it, and does what its buttons do.
pub fn entry_offers(words: Copied, acts: Vec<Act>) -> Vec<Offering> {
    amid(acts, copies(words))
}

/// The same for one whose value may be a password or key.
pub fn hiding(offers: Vec<Offering>, value: &str) -> Vec<Offering> {
    let hide = |offer| match offer {
        Offer::Copy(text) if text == value => Offer::CopyHidden(text),
        other => other,
    };
    offers.into_iter().map(|(does, shortcut, offer, can)| (does, shortcut, hide(offer), can)).collect()
}

/// The name of an entry, and what else of it can be copied, with what that is called.
type Copied<'a> = (&'a str, (&'static str, &'a str));

fn copies((name, (does, other)): Copied) -> Vec<Offering> {
    // The keys copy what is selected, and not a row.
    let offers = [("Copy name", name), (does, other)].into_iter().filter(|(_, text)| !text.trim().is_empty());
    offers.map(|(does, text)| (does.into(), "", Offer::Copy(text.into()), true)).collect()
}

/// [`entry_offers`] for an installed app, which can be added to the dock, or removed from it. Not where there is no
/// dock.
pub fn app_offers(u: &Ui, id: &str, words: Copied, acts: Vec<Act>) -> Vec<Offering> {
    let known = matches!(u.s.metrics.get(Metric::DockPinned).state, State::Ok | State::Stale);
    let pin = known.then(|| {
        let there = u.s.docked().iter().any(|other| other == id);
        let (does, action) =
            if there { ("Remove from the dock", Action::DockUnpin) } else { ("Add to the dock", Action::DockPin) };
        (does.into(), "", Offer::Pin(Call::new(action).with("id", id)), !u.s.alone())
    });
    amid(acts, pin.into_iter().chain(copies(words)))
}

/// [`entry_offers`] for the app at this place of the dock, of so many, which can be moved among them.
pub fn dock_offers(u: &Ui, (id, at, count): (&str, usize, usize), words: Copied, acts: Vec<Act>) -> Vec<Offering> {
    let to = |does: &str, shortcut, by: isize| {
        let to = at.checked_add_signed(by).filter(|to| *to < count);
        (does.into(), shortcut, Offer::MoveApp(id.into(), to.unwrap_or(at)), to.is_some() && !u.s.alone())
    };
    let moves = [to("Move up", "Alt+Up", -1), to("Move down", "Alt+Down", 1)];
    amid(acts, moves.into_iter().chain(copies(words)))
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

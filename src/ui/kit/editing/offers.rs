//! What the menu of something offers to do with it.

use std::rc::Rc;

use rune::Tx;

use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, State};
use crate::state::{AppState, Lever};
use crate::ui::kit::{Ui, star_words};

/// What a menu does to what was right-clicked.
#[derive(Clone, PartialEq, Debug)]
pub enum Offer {
    /// Does what a button of the row does.
    Press(Act),
    Copy(String),
    /// Copies what may be a password or key.
    CopyHidden(String),
    /// Makes a page a favorite, or no longer.
    Star(Hub),
    /// Moves a favorite up (-1) or down (1).
    Move(Hub, isize),
    /// Adds an app to the dock, or removes it.
    Pin(Call),
    /// Has an app of the dock go to this place.
    MoveApp(String, usize),
    /// Sets a slider.
    Level(Lever, f64),
    /// Asks for the value of a slider, which has this name.
    Type(Lever, String),
}

/// What a button of a row does.
#[derive(Clone)]
pub struct Act {
    /// What it is called, and the key of the button.
    pub does: String,
    pub own: String,
    /// Whether it can for now.
    pub can: bool,
    /// It takes something away.
    pub danger: bool,
    pub run: Pressing,
}

pub type Pressing = Rc<dyn Fn(&mut AppState, &mut Tx)>;

impl PartialEq for Act {
    fn eq(&self, other: &Act) -> bool {
        (&self.does, &self.own, self.can) == (&other.does, &other.own, other.can)
    }
}

impl std::fmt::Debug for Act {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} by {}", self.does, self.own)
    }
}

/// What the buttons of a row do around the rest of its menu. What takes something away comes last, far from the
/// pointer.
fn amid(acts: Vec<Act>, rest: impl IntoIterator<Item = Offered>) -> Vec<Offered> {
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

/// What it is called, its shortcut, what it does, and whether it can for now.
pub type Offered = (String, &'static str, Offer, bool);

/// Lets the name of an entry be copied, and what stands below it, and does what its buttons do.
pub fn entry_offers(words: Copied, acts: Vec<Act>) -> Vec<Offered> {
    amid(acts, copies(words))
}

/// The same for one whose value may be a password or key.
pub fn hiding(offers: Vec<Offered>, value: &str) -> Vec<Offered> {
    let hide = |offer| match offer {
        Offer::Copy(text) if text == value => Offer::CopyHidden(text),
        other => other,
    };
    offers.into_iter().map(|(does, shortcut, offer, can)| (does, shortcut, hide(offer), can)).collect()
}

/// The name of an entry, and what else of it can be copied, with what that is called.
type Copied<'a> = (&'a str, (&'static str, &'a str));

fn copies((name, (does, other)): Copied) -> Vec<Offered> {
    // The keys copy what is selected, and not a row.
    let offers = [("Copy name", name), (does, other)].into_iter().filter(|(_, text)| !text.trim().is_empty());
    offers.map(|(does, text)| (does.into(), "", Offer::Copy(text.into()), true)).collect()
}

/// [`entry_offers`] for an installed app, which can be added to the dock, or removed from it. Not where there is no
/// dock.
pub fn app_offers(u: &Ui, id: &str, words: Copied, acts: Vec<Act>) -> Vec<Offered> {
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
pub fn dock_offers(u: &Ui, (id, at, count): (&str, usize, usize), words: Copied, acts: Vec<Act>) -> Vec<Offered> {
    let to = |does: &str, shortcut, by: isize| {
        let to = at.checked_add_signed(by).filter(|to| *to < count);
        (does.into(), shortcut, Offer::MoveApp(id.into(), to.unwrap_or(at)), to.is_some() && !u.s.alone())
    };
    let moves = [to("Move up", "Alt+Up", -1), to("Move down", "Alt+Down", 1)];
    amid(acts, moves.into_iter().chain(copies(words)))
}

/// A favorite can be moved among the others, or be taken off.
pub fn page_offers(u: &Ui, hub: Hub) -> Vec<Offered> {
    let to = |by| u.s.neighbor(hub, by).is_some();
    vec![
        ("Move up".into(), "Alt+Up", Offer::Move(hub, -1), to(-1)),
        ("Move down".into(), "Alt+Down", Offer::Move(hub, 1), to(1)),
        (star_words(u, hub).into(), "", Offer::Star(hub), true),
    ]
}

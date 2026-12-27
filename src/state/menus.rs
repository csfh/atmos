//! The menus that are open, and what they offer.

use std::rc::Rc;
use std::time::Instant;

use rune::Tx;

use super::{AppState, Lever};
use crate::hub::Hub;
use crate::metrics::Call;

/// The open menu, whichever that is.
#[derive(Default)]
pub struct Menus {
    /// The menu of a text field, while it is open.
    pub editing: Option<EditMenu>,
    /// The menu of a text that can be copied, while it is open.
    pub context: Option<ContextMenu>,
    /// The highlighted option of a menu that is searched, which Enter chooses. In any other it is
    /// where it opened, which mostly is what is chosen, until the highlight has moved.
    pub pointed: Option<String>,
    /// What was typed to open a menu, and when the last letter was, if more may follow.
    pub word: Option<(String, Option<Instant>)>,
}

/// The open menu of a text field.
#[derive(Clone, PartialEq, Debug)]
pub struct EditMenu {
    /// The key of the field.
    pub field: String,
    /// Where in the box of the field it was asked for.
    pub at: (f32, f32),
    /// What is highlighted.
    pub on: Option<Edit>,
}

/// What can be done with the text of a field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// The open menu of what was right-clicked: a text, an entry of a list, or a page in the sidebar. An entry may have a
/// button for it as well.
#[derive(Clone, PartialEq, Debug)]
pub struct ContextMenu {
    pub offers: Vec<Offering>,
    /// The row that it is about, if it is all of one.
    pub row: Option<String>,
    /// Where in the window it was asked for, unless that was with a button.
    pub at: Option<(f32, f32)>,
    /// What had the keyboard, and has it again afterwards. It is the button that opened it.
    pub from: Option<String>,
}

/// What it is called, its shortcut, what it does, and whether it can for now.
pub type Offering = (String, &'static str, Offer, bool);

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

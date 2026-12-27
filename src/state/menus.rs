//! The menus that are open, and what they offer.

use std::time::Instant;

use atmos_protocol::Hub;
use atmos_protocol::view::{Button, Offered, Options, Pick, Place, Slide};
use rune::TextEdit;

use super::{AppState, Overlay};

/// With more options than this a menu can be searched.
pub const MANY: usize = 12;

/// The search field of a menu.
pub const MENU_FIND: &str = "menu-find";

/// The open menu, whichever that is.
#[derive(Default)]
pub struct Menus {
    /// The menu of a text field, while it is open.
    pub editing: Option<EditMenu>,
    /// The menu of a text that can be copied, while it is open.
    pub context: Option<ContextMenu>,
    /// What the open menu chooses for, if it does that.
    pub picking: Option<Picking>,
    /// The highlighted option of a menu that is searched, which Enter chooses. In any other it is
    /// where it opened, which mostly is what is chosen, until the highlight has moved.
    pub pointed: Option<String>,
    /// What was typed to open a menu, and when the last letter was, if more may follow.
    pub word: Option<(String, Option<Instant>)>,
}

/// The open menu of a pick.
#[derive(Clone, PartialEq, Debug)]
pub struct Picking {
    pub pick: Pick,
    /// The item, or the row of a list, that has it.
    pub of: Place,
    /// The highlighted option is to be chosen once what is typed was looked for: Return was pressed before that.
    pub entered: bool,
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
    /// Does what a button of the row does, which has this key.
    Press(Button, String),
    /// Goes to a page, as the button with this key does.
    Lead(Place, String),
    Copy(String),
    /// Copies what may be a password or key.
    CopyHidden(String),
    /// Makes a page a favorite, or no longer.
    Star(Hub),
    /// Moves a favorite up (-1) or down (1).
    Move(Hub, isize),
    /// Has a row of a list go to this place in it.
    MoveRow {
        list: String,
        row: String,
        to: usize,
    },
    /// Sets a slider.
    Level(Slide, f64),
    /// Asks for the value of a slider.
    Type(Slide),
}

impl AppState {
    /// Opens the menu with this key, with what was `typed` on its button. It highlights the option `at` this value.
    pub fn open_pick(&mut self, menu: &str, pick: &Pick, of: &Place, typed: &str, at: Option<String>) {
        let many = pick.options.len() > MANY;
        let mut find = TextEdit::new(if many { typed } else { "" });
        find.set_selection(find.text.len(), find.text.len());
        find.focused = many;
        self.form.fields.insert(MENU_FIND.into(), find);
        self.menu.word = (!typed.is_empty() && !many).then(|| (typed.to_string(), Some(Instant::now())));
        self.menu.pointed = at;
        self.menu.picking = Some(Picking { pick: pick.clone(), of: of.clone(), entered: false });
        self.overlay = Some(Overlay::Menu(menu.into()));
        self.feed.leave_options();
        self.search_pick();
    }

    /// Has atmosd look for what is typed in the open menu. The highlight goes to the first that it finds.
    pub fn search_pick(&mut self) {
        let query = self.typed(MENU_FIND).trim().to_string();
        let Some(picking) = &mut self.menu.picking else { return };
        picking.entered = false;
        if query.is_empty() {
            self.feed.leave_options();
        } else {
            self.feed.search_options(&picking.of, &picking.pick.label, &query);
        }
    }

    /// The options that the open menu shows, and what there is to say of a search of them.
    pub fn options<'a>(&'a self, pick: &'a Pick) -> (&'a [Offered], &'a str) {
        self.sought_options().map_or((&pick.options, ""), |found| (&found.options, &found.says))
    }

    /// By which other name of an option the search of the open menu has found it, if it was that.
    pub fn known_as(&self, option: &Offered) -> Option<&str> {
        self.sought_options()?.known.get(&option.value).map(String::as_str)
    }

    /// What was found of what is typed in the open menu. Nothing while nothing is.
    fn sought_options(&self) -> Option<&Options> {
        self.feed.found_options().filter(|_| !self.typed(MENU_FIND).trim().is_empty())
    }

    /// Chooses the highlighted option of the open menu, now or as soon as what is typed was looked for.
    pub fn enter_pick(&mut self) {
        if let Some(picking) = &mut self.menu.picking {
            picking.entered = true;
        }
        self.settle_pick();
    }

    /// Chooses the highlighted option of the open menu, once what is typed was looked for. Says whether it did.
    pub fn settle_pick(&mut self) -> bool {
        let Some(picking) = self.menu.picking.clone().filter(|picking| picking.entered) else { return false };
        if self.feed.is_searching_options() || !matches!(self.overlay, Some(Overlay::Menu(_))) {
            return false;
        }
        if let Some(open) = &mut self.menu.picking {
            open.entered = false;
        }
        let (all, _) = self.options(&picking.pick);
        let pointed = all.iter().find(|option| Some(&option.value) == self.menu.pointed.as_ref());
        let Some(value) = pointed.or(all.first()).map(|option| option.value.clone()) else { return false };
        self.choose(&picking.pick, &value);
        true
    }

    /// Chooses one of the options of a menu, which may need a file, and closes it.
    pub fn choose(&mut self, pick: &Pick, value: &str) {
        self.overlay = None;
        let call = pick.call(value);
        match &pick.file {
            Some(file) => self.with_file(file, &call),
            None if value != self.feed.picked(pick) => self.run(&call),
            None => {}
        }
    }
}

//! The sidebar as it was last seen.

use std::cell::Cell;
use std::rc::Rc;

use atmos_protocol::Hub;

/// How the sidebar lists the pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pages {
    Named,
    /// By their icons alone.
    Folded,
}

/// The open page in the sidebar, as it was last seen there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Revealed {
    pub hub: Hub,
    pub pages: Pages,
    /// How high the list was.
    pub room: f32,
    /// The list is where it was put for this page, and nobody has scrolled it since.
    pub placed: bool,
    /// How far it was scrolled then.
    pub landed: Option<f32>,
}

/// The list of the pages, as last drawn.
#[derive(Default)]
pub struct Sidebar {
    /// The page whose row in the sidebar was last scrolled into view.
    pub revealed: Option<Revealed>,
    /// How the sidebar lists the pages, as last drawn, or none while it lists what a search found.
    pub shown: Cell<Option<Pages>>,
    /// How high the list of pages is, once it was drawn.
    pub height: Cell<Option<f32>>,
    /// How far that list is scrolled, and how far it can be.
    pub scrolled: Rc<Cell<[f32; 2]>>,
    /// From where to where the row of the open page goes in it.
    pub row: Cell<Option<(f32, f32)>>,
    /// An arrow was pressed in the sidebar, which is about to open the page it leads to.
    pub stepping: bool,
    /// The window has no room for the names in the sidebar. The view keeps it current.
    pub narrow: Cell<bool>,
}

//! How far the page is scrolled.

use std::cell::Cell;
use std::rc::Rc;

use rune::ScrollPos;
use rune::live::Live;

/// The part of the open page that is in the window. The view keeps the cells current.
#[derive(Default)]
pub struct Scroll {
    /// How wide the open page is, once it was drawn.
    pub width: Cell<Option<f32>>,
    /// The element to scroll to. On a page that is still being read, it stays until all is there.
    pub to: Option<String>,
    /// How far the page is scrolled sideways in a window too narrow for it.
    pub across: Across,
    /// How far the page is scrolled, and how far it can be. The view keeps it current.
    pub at: Rc<Cell<[f32; 2]>>,
    /// How much of the page shows at a time.
    pub height: Rc<Cell<f32>>,
    /// From where to where an arrow last scrolled it.
    pub gliding: Option<(f32, f32)>,
    /// How far it was scrolled a frame ago.
    pub before: f32,
    /// How far to scroll the page that was gone back to.
    pub resume: Option<f32>,
}

/// How far the page is scrolled sideways, which the view keeps current without being built again.
pub struct Across {
    pub at: Rc<Cell<Option<ScrollPos>>>,
    /// Where its bar is in the window.
    pub thumb: Live<[f32; 4]>,
}

impl Default for Across {
    fn default() -> Across {
        Across { at: Rc::default(), thumb: Live::new([0.0; 4]) }
    }
}

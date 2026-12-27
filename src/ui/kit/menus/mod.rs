//! Pickers and the menus they open.

mod dropping;
mod option;
mod picker;
mod placing;
mod pointing;
mod search;
mod short;
mod trigger;
mod typing;

pub use dropping::{drop_menu, menu_item};
pub use option::app_icon;
pub use picker::picker;
pub use pointing::pointable;
pub use trigger::{menu_trigger, opened_by_keys, trigger_fill};

/// How far a menu is from what opened it.
const MENU_GAP: f32 = 4.0;

/// The widest a menu gets, which fits the narrowest window at the largest text size, and what an
/// option has beside its name. It is at least as wide as its button.
const MENU_MAX: f32 = 340.0;

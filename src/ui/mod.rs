//! How the window looks and what it does with keys, in a file for each part of it.

mod across;
pub(crate) mod charts;
pub mod crumbs;
mod drawings;
mod focus;
pub mod icons;
mod keys;
pub mod kit;
mod overlay;
pub mod page;
pub mod service;
mod shortcut;
mod sidebar;
mod titlebar;
mod window;

pub use focus::{LANDING, first_control};
pub use keys::on_key;
pub use sidebar::enter;
pub use window::{page_width, view};

/// How wide the sidebar is, open and folded to icons.
const SIDEBAR: f32 = 212.0;
const RAIL: f32 = 56.0;

/// The sidebar while it is open over the page. It takes no room from that, so what is found can say more. The
/// page is still to be seen in the narrowest window.
const OVER: f32 = 320.0;
const BAR: f32 = 46.0;

/// Below this width the sidebar folds to icons, so a half-tiled window keeps its page readable.
const FOLD: f32 = 760.0;

/// What a page needs to be laid out well. A window that is narrower scrolls sideways.
const LEAST: (f32, f32) = (560.0, 300.0);

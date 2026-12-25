//! What lies over the page: dialogs, and the bar that asks whether to keep a change.

mod dialog;
mod gone;
mod toasts;
mod trials;

pub use dialog::{CANCEL, dialog};
pub use gone::gone;
pub use toasts::toasts;
pub use trials::trials;

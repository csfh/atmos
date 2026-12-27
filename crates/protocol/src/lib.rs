//! What atmosd and its window say to each other, and what the two have in common: the pages, and the shortcuts that
//! work anywhere in the window.

mod calls;
mod dialect;
mod entry;
mod format;
mod hub;
mod place;
mod scale;
mod shortcut;
mod telling;
pub mod view;
pub mod wire;

use serde::{Deserialize, Deserializer};

pub use dialect::DIALECT;
pub use hub::Hub;
pub use shortcut::Shortcut;

/// What there is, or nothing of it where atmosd says that there is none.
fn or_none<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(from: D) -> Result<T, D::Error> {
    Ok(Option::deserialize(from)?.unwrap_or_default())
}

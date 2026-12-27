//! Where the keyboard focus goes when a page opens, and how it is shown.

mod first;
mod landing;
mod noting;

pub use first::first_control;
pub use landing::LANDING;
pub(super) use landing::{fetch, landing};
pub(super) use noting::{note_arrival, note_tab};

use rune::Tx;

/// What has the focus, if that is something to press or to type in.
pub(super) fn focused(tx: &Tx) -> Option<&str> {
    tx.focused().filter(|&key| key != LANDING && key != landing::ARRIVING)
}

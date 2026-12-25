//! Where things are, and that they have room.

mod cutting;
mod looks;
mod told;
mod window;
mod wrapping;

use atmos::Hub;

/// An app that starts at login is in both lists of apps, with the same switch.
fn is_one_switch(hub: Hub, name: &str) -> bool {
    hub == Hub::Applications && name.starts_with("Starts at login: ")
}

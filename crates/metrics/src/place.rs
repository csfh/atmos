//! Places on the pages.

use crate::Hub;
use crate::view::Place;

/// The start of a page.
impl From<Hub> for Place {
    fn from(hub: Hub) -> Place {
        Place { page: hub.slug().into(), ..Place::default() }
    }
}

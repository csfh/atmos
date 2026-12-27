//! The keys that elements go by, for what draws them and for what looks for them.

use atmos_protocol::Hub;

/// The key of what scrolls on a page.
pub fn page_key(hub: Hub) -> String {
    format!("page-scroll-{}", hub.slug())
}

/// A key without the slash that would make it a path.
pub fn safe(key: &str) -> String {
    key.replace('/', "∕")
}

//! Who is at the other end of a window: atmosd, or what stands in for it in a test.

use std::any::Any;
use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::Value as Json;

use super::News;
use atmos_protocol::Hub;

pub trait Peer: Any {
    /// Has it tell what is on this page, in [`News::Page`].
    fn show(&self, page: Hub);

    /// Has it tell what a search finds, in [`News::Found`], or no longer.
    fn search(&self, query: Option<&str>);

    /// Has it tell what the search of a list finds, in [`News::Sought`], or no longer if nothing is typed.
    fn seek(&self, list: &str, query: &str);

    /// Asks for pictures by their files, each with the version that is here. The answer is [`News::Pictures`]. False
    /// when there is nobody to ask.
    fn pictures(&self, files: &BTreeMap<String, String>) -> bool;

    /// Has it keep how this window looks, unless it hasn't said yet how the last one did.
    fn keep_window(&self, text: &str) -> bool;

    /// Sends a request with an id from [`QUESTIONS`](super::QUESTIONS) or from [`JOBS`](super::JOBS) on. The answer is
    /// [`News::Told`] or [`News::Answer`]. False when there is nobody to send it to.
    fn send(&self, body: &Json) -> bool;

    /// Waits until there is something to [`Peer::take`], and says whether there is.
    fn wait(&self, patience: Duration) -> bool;

    /// What there is to tell. Whoever takes it is about to show it.
    fn take(&self) -> Vec<News>;
}

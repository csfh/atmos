//! What atmosd is asked over the connection.

use std::collections::BTreeMap;
use std::os::unix::net::UnixStream;

use serde_json::{Value as Json, json};

use super::Shown;
use atmos_protocol::{Hub, wire};

/// The ids of requests, which their answers carry. Nobody waits for the answer to one without its own.
const SHOWN: u32 = 1;
pub const REFRESH: u32 = 2;
/// Asks for what [`Link::pictures`](super::Link::pictures) does.
pub(super) const PICTURES: u32 = 4;
/// How the last window looked, and how this one does.
pub(super) const LAST_WINDOW: u32 = 5;
pub(super) const KEEP_WINDOW: u32 = 6;
/// Asks atmosd to restart.
pub const RESTART: u32 = 7;
/// Asks for a file or a folder, of which one is chosen at a time.
pub(super) const FILE: u32 = 8;
/// Questions are numbered from here. Of those about the same thing only the last one's answer counts.
pub const QUESTIONS: u32 = 1000;
/// Changes and actions are numbered from here.
pub const JOBS: u32 = 1_000_000;

/// Has atmosd tell what this shows and what is around it, and again whenever it is another way.
pub(super) fn show(stream: &UnixStream, shown: &Shown) -> std::io::Result<()> {
    send(stream, &json!({"id": SHOWN, "op": "frame.open"}))?;
    if let Some(query) = &shown.search {
        search(stream, Some(query))?;
    }
    open(stream, shown)
}

/// The same for another page, with what is around it as before.
pub(super) fn open(stream: &UnixStream, Shown { page, sought, .. }: &Shown) -> std::io::Result<()> {
    send(stream, &json!({"id": SHOWN, "op": "pages.open", "key": page.slug()}))?;
    sought.iter().try_for_each(|(list, query)| seek(stream, list, query))
}

/// Has it tell what the search of a list of the open page finds.
pub(super) fn seek(stream: &UnixStream, list: &str, query: &str) -> std::io::Result<()> {
    send(stream, &json!({"id": SHOWN, "op": "pages.search", "key": list, "value": query}))
}

/// Has it read pages, one of which is likely to be opened next.
pub fn near(pages: &[Hub]) -> Json {
    let names: Vec<_> = pages.iter().map(|hub| hub.slug()).collect();
    json!({"id": SHOWN, "op": "pages.near", "names": names})
}

/// Has it tell what a search finds, or no longer.
pub(super) fn search(stream: &UnixStream, query: Option<&str>) -> std::io::Result<()> {
    match query {
        Some(query) => send(stream, &json!({"id": SHOWN, "op": "search.open", "key": query})),
        None => send(stream, &json!({"id": SHOWN, "op": "search.close"})),
    }
}

/// Has atmosd tell nothing more of it.
pub(super) fn close(stream: &UnixStream) -> std::io::Result<()> {
    send(stream, &json!({"id": SHOWN, "op": "pages.close"}))
}

pub(super) fn ask_pictures(stream: &UnixStream, files: &BTreeMap<String, String>) -> std::io::Result<()> {
    send(stream, &json!({"id": PICTURES, "op": "pictures.get", "value": files}))
}

pub(super) fn ask_last_window(stream: &UnixStream) -> std::io::Result<()> {
    send(stream, &json!({"id": LAST_WINDOW, "op": "window.last"}))
}

pub(super) fn keep_window(stream: &UnixStream, text: &str) -> std::io::Result<()> {
    send(stream, &json!({"id": KEEP_WINDOW, "op": "window.keep", "value": text}))
}

/// What to ask atmosd for to have a file or a folder chosen.
pub fn choose(dialog: &Json) -> Json {
    json!({"id": FILE, "op": "files.choose", "value": dialog})
}

pub(super) fn send(stream: &UnixStream, body: &Json) -> std::io::Result<()> {
    wire::write(stream, body)
}

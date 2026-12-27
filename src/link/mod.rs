//! The connection to the atmosd service, kept by one thread. It is all that the window has to do with atmosd: that
//! is started by the `atmos` command, and again by systemd or by itself.

mod connection;
mod lost;
mod messages;
mod requests;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rune::Waker;
use serde_json::Value as Json;

pub use lost::Lost;
pub use messages::{Chosen, Done, Fetched, Refusal};
pub use requests::{JOBS, QUESTIONS, REFRESH, RESTART, choose, near};

use atmos_metrics::Hub;
use atmos_metrics::view::{Found, Frame, Plot, Sought, Update};
use atmos_metrics::wire::Value;
use connection::UNSEEN;
use requests::{ask_pictures, close, keep_window, open, search, seek, send, show};

pub enum News {
    /// What is new about the open page.
    Page(Update),
    /// Its charts, all of them.
    Charts(Vec<Plot>),
    /// What is around the pages.
    Frame(Frame),
    /// What the open search finds.
    Found(Found),
    /// What the search of a list of the open page finds.
    Sought(Sought),
    /// The pictures that were asked for with [`Link::pictures`], but for those that would have been too much.
    Pictures(Option<BTreeMap<String, Fetched>>),
    /// How the last window looked.
    LastWindow(String),
    /// What came of the dialog for a file or a folder.
    File(Chosen),
    /// The answer to a question, which is for who asked with this id.
    Told(u32, Result<Value, String>),
    /// How a change or an action went: what atmosd says about it, or why it failed.
    Answer(u32, Result<Done, Refusal>),
    /// Whoever asked for a change closed the prompt for the password.
    Dismissed(u32),
    Connected,
    /// Nothing more is told, and why.
    Lost(Lost),
    /// The connection ended, so what was asked on it stays unanswered.
    Dropped,
}

/// What a window shows.
#[derive(Clone, PartialEq)]
struct Shown {
    page: Hub,
    /// What its lists are searched for, by their keys.
    sought: BTreeMap<String, String>,
    /// What is searched for, while somebody does.
    search: Option<String>,
}

/// Dropping it ends the thread and the connection.
pub struct Link(Arc<Shared>);

struct Shared {
    socket: Option<PathBuf>,
    waker: Waker,
    inner: Mutex<Inner>,
    changed: Condvar,
}

#[derive(Default)]
struct Inner {
    /// What to have told on every connection.
    shown: Option<Shown>,
    /// The open connection. Taking it out before closing marks the end as intended.
    stream: Option<UnixStream>,
    /// Whether atmosd has said how the last window looked, which it does once.
    recalled: bool,
    /// Whether atmosd said anything on it. The system connects also to one that hangs.
    heard: bool,
    news: Vec<News>,
    /// Since when some of it waits to be taken.
    waits: Option<Instant>,
    /// Whether atmosd tells nothing of it, as nobody sees this window. For one that is left open on another
    /// workspace it would go on reading around the clock, and take from the battery.
    rests: bool,
    closed: bool,
}

impl Link {
    pub fn start(socket: Option<PathBuf>, waker: Waker) -> Link {
        let shared = Arc::new(Shared { socket, waker, inner: Mutex::default(), changed: Condvar::new() });
        let own = shared.clone();
        std::thread::Builder::new().name("atmosd".into()).spawn(move || own.run()).expect("start the atmosd thread");
        Link(shared)
    }

    /// One that nobody is at the other end of, with this to take.
    #[cfg(test)]
    pub fn told(news: Vec<News>) -> Link {
        let inner = Mutex::new(Inner { news, ..Inner::default() });
        Link(Arc::new(Shared { socket: None, waker: Arc::new(|| ()), inner, changed: Condvar::new() }))
    }

    /// Has atmosd tell what is on this page, in `News::Page`.
    pub fn show(&self, page: Hub) {
        let mut inner = self.0.lock();
        let search = inner.shown.take().and_then(|had| had.search);
        let shown = Shown { page, sought: BTreeMap::new(), search };
        if let Some(stream) = &inner.stream {
            // A failed write shows up as the end of the connection.
            let _ = if inner.rests { show(stream, &shown) } else { open(stream, &shown) };
        }
        inner.shown = Some(shown);
        inner.rests = false;
        // What is left of another page is nothing to show any more.
        inner.news.retain(|news| !matches!(news, News::Page(_) | News::Charts(_) | News::Sought(_)));
        self.0.changed.notify_all();
    }

    /// Has atmosd tell what a search finds, in `News::Found`, or no longer.
    pub fn search(&self, query: Option<&str>) {
        let mut inner = self.0.lock();
        let Some(shown) = &mut inner.shown else { return };
        shown.search = query.map(Into::into);
        if let Some(stream) = &inner.stream {
            let _ = search(stream, query);
        }
        inner.news.retain(|news| !matches!(news, News::Found(_)));
    }

    /// Has atmosd tell what the search of a list finds, in `News::Sought`, or no longer if nothing is typed.
    pub fn seek(&self, list: &str, query: &str) {
        let mut inner = self.0.lock();
        let Some(shown) = &mut inner.shown else { return };
        match query {
            "" => _ = shown.sought.remove(list),
            _ => _ = shown.sought.insert(list.into(), query.into()),
        }
        if let Some(stream) = &inner.stream {
            let _ = seek(stream, list, query);
        }
    }

    /// Asks for pictures by their files, each with the version that is here. The answer is `News::Pictures`. False
    /// when there is nobody to ask.
    pub fn pictures(&self, files: &BTreeMap<String, String>) -> bool {
        let inner = self.0.lock();
        inner.heard && inner.stream.as_ref().is_some_and(|stream| ask_pictures(stream, files).is_ok())
    }

    /// Has atmosd keep how this window looks, unless it hasn't said yet how the last one did.
    pub fn keep_window(&self, text: &str) -> bool {
        let inner = self.0.lock();
        inner.recalled && inner.stream.as_ref().is_some_and(|stream| keep_window(stream, text).is_ok())
    }

    /// Waits until there is something to [`Link::take`], and says whether there is.
    pub fn wait(&self, patience: Duration) -> bool {
        let waited = self.0.changed.wait_timeout_while(self.0.lock(), patience, |inner| inner.news.is_empty());
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }

    /// Sends a request with an id from [`QUESTIONS`] or from [`JOBS`] on. The answer is `News::Told` or
    /// `News::Answer`. False when there is nobody to send it to.
    pub fn send(&self, body: &Json) -> bool {
        let inner = self.0.lock();
        // One that hangs would do it whenever it goes on, long after it is said to have failed.
        inner.heard && inner.stream.as_ref().is_some_and(|stream| send(stream, body).is_ok())
    }

    /// What there is to tell. Whoever takes it is about to show it.
    pub fn take(&self) -> Vec<News> {
        let mut inner = self.0.lock();
        inner.waits = None;
        if std::mem::take(&mut inner.rests)
            && let (Some(stream), Some(shown)) = (&inner.stream, &inner.shown)
        {
            let _ = show(stream, shown);
        }
        std::mem::take(&mut inner.news)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let mut inner = self.0.lock();
        inner.closed = true;
        inner.hang_up();
        self.0.changed.notify_all();
    }
}

impl Inner {
    fn hang_up(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Queues news in place of any it outdates. Only of a page each says something else, and there are no more of
    /// these once the window isn't seen.
    fn push(&mut self, news: News) {
        self.news.retain(|old| match (old, &news) {
            (News::Frame(_), News::Frame(_))
            | (News::Charts(_), News::Charts(_))
            | (News::Found(_), News::Found(_)) => false,
            (News::Lost(_) | News::Connected, News::Lost(_) | News::Connected) => false,
            _ => true,
        });
        self.news.push(news);
        self.waits.get_or_insert_with(Instant::now);
    }

    /// Has atmosd tell nothing more once the window isn't seen.
    fn rest(&mut self) {
        if self.rests || self.waits.is_none_or(|since| since.elapsed() < UNSEEN) {
            return;
        }
        if let Some(stream) = &self.stream {
            self.rests = close(stream).is_ok();
        }
    }

    fn wanted(&self) -> bool {
        !self.closed && self.shown.is_some()
    }
}

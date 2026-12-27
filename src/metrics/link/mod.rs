//! The connection to the atmosd service, kept by one thread.

mod connection;
mod messages;
mod requests;
mod starting;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rune::Waker;
use rustix::net::sockopt::socket_peercred;
use rustix::process::{PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use serde_json::Value as Json;

pub use messages::{Done, Fetched};
pub use requests::{JOBS, REFRESH};
pub use starting::show_log;

use super::{Chart, History, Metric, Place, Reading};
use connection::{UNSEEN, mismatch};
use requests::{PAST, ask_chart, ask_history, ask_pictures, keep_window, send, watch};

/// Why there is no atmosd when there is one that hangs.
pub const HANGS: &str = "the Atmos service stopped answering";

/// Why there is no atmosd for a window that was open while another version was installed.
pub const UPDATED: &str = "Atmos was updated while it was open";

pub enum News {
    Reading(Metric, Reading),
    History(Metric, Result<History, String>),
    /// How a metric went lately, for who asked with [`Link::past`].
    Past(History),
    /// The pictures that were asked for with [`Link::pictures`], but for those that would have been too much.
    Pictures(BTreeMap<String, Fetched>),
    /// How the last window looked.
    LastWindow(String),
    /// How a change or an action went: what atmosd says about it, or why it failed.
    Answer(u32, Result<Done, String>),
    /// Whoever asked for a change closed the prompt for the password.
    Dismissed(u32),
    Connected,
    /// Readings have stopped, and why.
    Lost(String),
    /// The connection ended, so what was asked on it stays unanswered.
    Dropped,
}

/// Dropping it ends the thread and the connection.
pub struct Link(Arc<Shared>);

struct Shared {
    place: Place,
    waker: Waker,
    inner: Mutex<Inner>,
    changed: Condvar,
}

#[derive(Default)]
struct Inner {
    want: Vec<Metric>,
    /// The charts of the open page, asked for again on every connection.
    charts: Vec<Chart>,
    /// The open connection. Taking it out before closing marks the end as intended.
    stream: Option<UnixStream>,
    /// Whether atmosd has said how the last window looked, which it does once.
    recalled: bool,
    /// Whether atmosd said anything on it. The system connects also to one that hangs.
    heard: bool,
    news: Vec<News>,
    /// Since when some of it waits to be taken.
    waits: Option<Instant>,
    /// Whether atmosd reads nothing for this window, as nobody sees it. For one that is left open on another
    /// workspace it would go on around the clock, and take from the battery.
    rests: bool,
    closed: bool,
    /// Whether to try again at once.
    hurry: bool,
}

impl Link {
    pub fn start(place: Place, waker: Waker) -> Link {
        let shared = Arc::new(Shared { place, waker, inner: Mutex::default(), changed: Condvar::new() });
        let own = shared.clone();
        std::thread::Builder::new().name("atmosd".into()).spawn(move || own.run()).expect("start the atmosd thread");
        Link(shared)
    }

    /// One that nobody is at the other end of, with this to take.
    #[cfg(test)]
    pub fn told(news: Vec<News>) -> Link {
        let place = Place { socket: None, atmosd: None, state: None, unit: false };
        let inner = Mutex::new(Inner { news, ..Inner::default() });
        Link(Arc::new(Shared { place, waker: Arc::new(|| ()), inner, changed: Condvar::new() }))
    }

    pub fn want(&self, metrics: &[Metric]) {
        let mut inner = self.0.lock();
        inner.want = metrics.to_vec();
        inner.rests = false;
        if metrics.is_empty() {
            inner.charts.clear();
            inner.hang_up();
        } else if let Some(stream) = &inner.stream {
            // A failed write shows up as the end of the connection.
            let _ = watch(stream, metrics);
        }
        self.0.changed.notify_all();
    }

    /// Asks for charts. The answers are `News::History`.
    pub fn chart(&self, charts: &[Chart]) {
        let mut inner = self.0.lock();
        inner.charts = charts.to_vec();
        if let Some(stream) = &inner.stream {
            for chart in charts {
                let _ = ask_chart(stream, chart);
            }
        }
    }

    /// Asks once how a metric went lately. The answer is `News::Past`.
    pub fn past(&self, chart: &Chart) {
        if let Some(stream) = &self.0.lock().stream {
            let _ = ask_history(stream, PAST, chart);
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

    /// Sends a request with an id from [`JOBS`] on. The answer is `News::Answer`. False when there
    /// is nobody to send it to.
    pub fn send(&self, body: &Json) -> bool {
        let inner = self.0.lock();
        // One that hangs would do it whenever it goes on, long after it is said to have failed.
        inner.heard && inner.stream.as_ref().is_some_and(|stream| send(stream, body).is_ok())
    }

    /// Tries to connect now rather than in a while.
    pub fn hurry(&self) {
        self.0.lock().hurry = true;
        self.0.changed.notify_all();
    }

    /// Ends an atmosd that hangs, which can't be asked to, and has another started. The system knows whose
    /// socket it is.
    pub fn end(&self) -> Result<(), String> {
        const OTHER: &str = "another program answers in its place";
        let socket = self.0.place.socket.as_deref().ok_or("XDG_RUNTIME_DIR is not set")?;
        match UnixStream::connect(socket) {
            Ok(stream) => {
                let end = || {
                    let pid = socket_peercred(&stream)?.pid;
                    let process = pidfd_open(pid, PidfdFlags::empty())?;
                    let program = std::fs::read_link(format!("/proc/{}/exe", pid.as_raw_nonzero()))?;
                    // Its file may be gone since, which is said after its name.
                    let name = program.file_name().and_then(|name| name.to_str()).unwrap_or_default();
                    if name.trim_end_matches(" (deleted)") != "atmosd" {
                        return Err(std::io::Error::other(OTHER));
                    }
                    pidfd_send_signal(process, Signal::KILL)?;
                    Ok(())
                };
                end().map_err(|e: std::io::Error| e.to_string())?;
            }
            // It ended by itself.
            Err(e) if matches!(e.kind(), ErrorKind::ConnectionRefused | ErrorKind::NotFound) => {}
            Err(e) => return Err(e.to_string()),
        }
        self.hurry();
        Ok(())
    }

    /// What there is to tell. Whoever takes it is about to show it.
    pub fn take(&self) -> Vec<News> {
        let mut inner = self.0.lock();
        inner.waits = None;
        if std::mem::take(&mut inner.rests)
            && let Some(stream) = &inner.stream
        {
            let _ = watch(stream, &inner.want);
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

    /// Queues news in place of any it outdates. A hidden window may not collect it for hours, so
    /// the queue holds at most one reading and one history per metric, and one loss.
    fn push(&mut self, news: News) {
        self.news.retain(|old| match (old, &news) {
            (News::Reading(a, _), News::Reading(b, _)) => a != b,
            (News::History(a, _), News::History(b, _)) => a != b,
            (News::Past(_), News::Past(_)) => false,
            (News::Lost(_) | News::Connected, News::Lost(_) | News::Connected) => false,
            _ => true,
        });
        self.news.push(news);
        self.waits.get_or_insert_with(Instant::now);
    }

    /// Has atmosd read nothing more once the window isn't seen.
    fn rest(&mut self) {
        if self.rests || self.waits.is_none_or(|since| since.elapsed() < UNSEEN) {
            return;
        }
        if let Some(stream) = &self.stream {
            self.rests = watch(stream, &[]).is_ok();
        }
    }

    fn wanted(&self) -> bool {
        !self.closed && !self.want.is_empty()
    }
}

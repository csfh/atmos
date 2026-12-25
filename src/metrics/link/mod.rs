//! The connection to the atmosd service, kept by one thread.

mod messages;
mod requests;
mod starting;
#[cfg(test)]
mod tests;

use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rune::Waker;
use rustix::net::sockopt::socket_peercred;
use rustix::process::{PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use serde_json::Value as Json;

pub use requests::{JOBS, REFRESH};
pub use starting::show_log;

use super::{Chart, History, Metric, Place, Reading, wire};
use messages::{Message, understand};
use requests::{PAST, ask_chart, ask_history, send, watch};
use starting::{Way, start};

/// How long a started atmosd has to open its socket.
const STARTUP: Duration = Duration::from_secs(2);

/// How often it is looked for an atmosd that another has started.
const LOOK: Duration = Duration::from_millis(300);

/// The wait before trying again. An atmosd from an older build needs about as long to notice that
/// it was replaced.
const RETRY: Duration = Duration::from_secs(5);

/// How long before the first try after a connection that lasted. An atmosd that was replaced or
/// restarted is back by then.
const SOON: Duration = Duration::from_millis(500);

/// How often atmosd says it is alive.
const PULSE: Duration = Duration::from_secs(5);

/// For how long news stays uncollected until nobody can be seeing the window: it is drawn for each, but not on
/// a workspace that isn't shown, or behind a lock screen. A window that is only behind another one is, too.
const UNSEEN: Duration = Duration::from_secs(10);

/// Why there is no atmosd when there is one that hangs.
pub const HANGS: &str = "the Atmos service stopped answering";

/// Why there is no atmosd for a window that was open while another version was installed.
pub const UPDATED: &str = "Atmos was updated while it was open";

const MISMATCH: &str =
    "the Atmos service is from a different build. Reopen Atmos. If that doesn't help, run `atmos install`";

/// Why an atmosd of another build is of no use here.
fn mismatch() -> String {
    if crate::single::replaced().is_some() { UPDATED } else { MISMATCH }.into()
}

pub enum News {
    Reading(Metric, Reading),
    History(Metric, Result<History, String>),
    /// How a metric went lately, for who asked with [`Link::past`].
    Past(History),
    /// How a change or an action went: what atmosd says about it, or why it failed.
    Answer(u32, Result<String, String>),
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

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn post(&self, news: News) {
        self.lock().push(news);
        (self.waker)();
    }

    fn run(&self) {
        // atmosd collects whatever page is open. If it can't start, the first page to need it says so.
        drop(self.open());
        let mut hurried = false;
        loop {
            let waited = self.changed.wait_while(self.lock(), |i| !i.closed && i.want.is_empty());
            if waited.unwrap_or_else(PoisonError::into_inner).closed {
                return;
            }
            let begun = Instant::now();
            let opened = self.open();
            let answered = opened.is_ok();
            let ended = opened.and_then(|stream| self.follow(stream));
            self.post(News::Dropped);
            let Err(reason) = ended else {
                continue; // hung up on purpose
            };
            self.post(News::Lost(reason));
            // Whoever has it try right as an atmosd ends may still get that one, which then hangs up.
            let caught = hurried && answered;
            let pause = if begun.elapsed() > RETRY || caught { SOON } else { RETRY };
            hurried = self.rest(pause, answered);
        }
    }

    /// Waits before the next try, or until an atmosd is there that wasn't. Others start it too, such as
    /// an update. One that was there all along is what the last try failed with.
    /// Says whether it was told to hurry.
    fn rest(&self, pause: Duration, answered: bool) -> bool {
        let until = Instant::now() + pause;
        let mut gone = !answered;
        loop {
            let left = until.saturating_duration_since(Instant::now()).min(LOOK);
            let waited = self.changed.wait_timeout_while(self.lock(), left, |i| i.wanted() && !i.hurry);
            let (mut inner, timeout) = waited.unwrap_or_else(PoisonError::into_inner);
            if !timeout.timed_out() || Instant::now() >= until {
                return std::mem::take(&mut inner.hurry);
            }
            drop(inner);
            let there = self.place.socket.as_deref().is_some_and(|socket| UnixStream::connect(socket).is_ok());
            if there && gone {
                return false;
            }
            gone |= !there;
        }
    }

    /// Connects, starting atmosd when nothing answers.
    fn open(&self) -> Result<UnixStream, String> {
        let socket = self.place.socket.as_deref().ok_or("XDG_RUNTIME_DIR is not set")?;
        if let Ok(stream) = UnixStream::connect(socket) {
            return Ok(stream);
        }
        let atmosd = self
            .place
            .atmosd
            .as_deref()
            .ok_or("the Atmos service was not found. Reinstall Atmos, or run `just build` in its source")?;
        let mut ways =
            if self.place.unit { &[Way::Service, Way::Unit, Way::Direct][..] } else { &[Way::Direct] }.iter();
        let mut next = || {
            let mut failed = None;
            for way in ways.by_ref() {
                match start(atmosd, socket, self.place.state.as_deref(), way) {
                    Ok(child) => return Ok(child),
                    Err(e) => failed = Some(format!("the Atmos service did not start: {e}")),
                }
            }
            Err(failed.unwrap_or(
                "the Atmos service stopped as it started. Reinstall Atmos, or run `just build` in its source".into(),
            ))
        };
        let mut child = next()?;
        let deadline = Instant::now() + STARTUP;
        let result = loop {
            if let Ok(stream) = UnixStream::connect(socket) {
                break Ok(stream);
            }
            // Success means another window's atmosd got there first.
            if let Ok(Some(status)) = child.try_wait()
                && !status.success()
            {
                match next() {
                    Ok(another) => child = another,
                    Err(reason) => break Err(reason),
                }
            }
            if Instant::now() > deadline {
                break Err("the Atmos service did not answer".to_string());
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        // Collects its exit status, so it doesn't stay behind as a zombie.
        std::thread::spawn(move || child.wait());
        result
    }

    /// Passes readings on until the connection ends. Ok when this side ended it.
    fn follow(&self, stream: UnixStream) -> Result<(), String> {
        let reader = stream.try_clone().map_err(|e| e.to_string())?;
        // The window writes from its own thread, so it must never wait on a stuck atmosd.
        stream.set_write_timeout(Some(Duration::from_millis(50))).map_err(|e| e.to_string())?;
        {
            let mut inner = self.lock();
            if !inner.wanted() {
                return Ok(());
            }
            let _ = watch(&stream, &inner.want);
            for chart in &inner.charts {
                let _ = ask_chart(&stream, chart);
            }
            inner.stream = Some(stream);
            inner.heard = false;
            inner.rests = false;
        }
        let reason = self.read(BufReader::new(reader));
        match self.lock().stream.take() {
            Some(_) => Err(reason),
            None => Ok(()),
        }
    }

    /// Reads messages until the connection ends, and says why it did.
    fn read(&self, mut stream: BufReader<UnixStream>) -> String {
        let mut heard = false;
        loop {
            // atmosd greets at once, and then sends every reading, failed ones too, and a pulse. So silence
            // means it hangs.
            let beat = {
                let mut inner = self.lock();
                inner.rest();
                if inner.rests { None } else { inner.want.iter().filter_map(|m| m.every()).min() }
            };
            let quiet = match heard {
                true => beat.map_or(PULSE * 3, |beat| (beat * 3).clamp(PULSE, PULSE * 3)),
                false => PULSE,
            };
            let _ = stream.get_ref().set_read_timeout(Some(quiet));
            let sent = match wire::read(&mut stream) {
                Ok(sent) => sent,
                Err(e) => match e.kind() {
                    // Reset, if it left something unread.
                    ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset => return "the Atmos service stopped".into(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut => {
                        return HANGS.into();
                    }
                    ErrorKind::InvalidData => return mismatch(),
                    _ => return format!("the connection to the Atmos service was lost: {e}"),
                },
            };
            let message = understand(sent);
            if !heard && !matches!(message, Message::Fault(_)) {
                heard = true;
                self.lock().heard = true;
                self.post(News::Connected);
            }
            match message {
                Message::Reading(metric, reading) => self.post(News::Reading(metric, reading)),
                Message::History(metric, found) => self.post(News::History(metric, found)),
                Message::Past(history) => self.post(News::Past(history)),
                Message::Answer(id, answer) => self.post(News::Answer(id, answer)),
                Message::Dismissed(id) => self.post(News::Dismissed(id)),
                Message::Restarting => drop(self.lock().stream.take()),
                Message::Other => {}
                Message::Fault(reason) => return reason,
            }
        }
    }
}

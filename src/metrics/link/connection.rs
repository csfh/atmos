//! The thread that keeps the connection to atmosd: it connects, reads, and tries again.

use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::sync::{MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::messages::{Message, understand};
use super::requests::{ask_chart, ask_last_window, watch};
use super::starting::{Way, start};
use super::{HANGS, Inner, News, Shared, UPDATED};
use crate::metrics::wire;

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
pub(super) const UNSEEN: Duration = Duration::from_secs(10);

const MISMATCH: &str =
    "the Atmos service is from a different build. Reopen Atmos. If that doesn't help, run `atmos install`";

/// Why an atmosd of another build is of no use here.
pub(super) fn mismatch() -> String {
    if crate::single::replaced().is_some() { UPDATED } else { MISMATCH }.into()
}

impl Shared {
    pub(super) fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn post(&self, news: News) {
        self.lock().push(news);
        self.changed.notify_all();
        (self.waker)();
    }

    pub(super) fn run(&self) {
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
            if !inner.recalled {
                let _ = ask_last_window(&stream);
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
                Message::Pictures(found) => self.post(News::Pictures(found)),
                Message::LastWindow(text) => {
                    self.lock().recalled = true;
                    self.post(News::LastWindow(text));
                }
                Message::Answer(id, answer) => self.post(News::Answer(id, answer)),
                Message::Dismissed(id) => self.post(News::Dismissed(id)),
                Message::Restarting => drop(self.lock().stream.take()),
                Message::Other => {}
                Message::Fault(reason) => return reason,
            }
        }
    }
}

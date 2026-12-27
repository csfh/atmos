//! The thread that keeps the connection to atmosd: it connects, reads, and tries again.

use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::sync::{MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::messages::{Message, understand};
use super::requests::{ask_chart, ask_last_window, watch};
use super::{ABSENT, HANGS, Inner, News, Shared, UPDATED};
use crate::metrics::wire;

/// How long an atmosd that is about to be there has to open its socket.
const STARTUP: Duration = Duration::from_secs(2);

/// How often it is looked for an atmosd that is back.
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
        // One that was just started, as with this window, needs a moment.
        let mut patience = STARTUP;
        loop {
            let waited = self.changed.wait_while(self.lock(), |i| !i.closed && i.want.is_empty());
            if waited.unwrap_or_else(PoisonError::into_inner).closed {
                return;
            }
            let begun = Instant::now();
            let opened = self.open(patience);
            let answered = opened.is_ok();
            let ended = opened.and_then(|stream| self.follow(stream));
            self.post(News::Dropped);
            let Err(reason) = ended else {
                patience = STARTUP;
                continue; // hung up on purpose, or it starts again
            };
            patience = Duration::ZERO;
            self.post(News::Lost(reason));
            self.rest(if begun.elapsed() > RETRY { SOON } else { RETRY }, answered);
        }
    }

    /// Waits before the next try, or until an atmosd is there that wasn't. One that was there all along is what the
    /// last try failed with.
    fn rest(&self, pause: Duration, answered: bool) {
        let until = Instant::now() + pause;
        let mut gone = !answered;
        loop {
            let left = until.saturating_duration_since(Instant::now()).min(LOOK);
            let waited = self.changed.wait_timeout_while(self.lock(), left, |i| i.wanted());
            if !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out() || Instant::now() >= until {
                return;
            }
            let there = self.socket.as_deref().is_some_and(|socket| UnixStream::connect(socket).is_ok());
            if there && gone {
                return;
            }
            gone |= !there;
        }
    }

    /// Connects, which may take this long.
    fn open(&self, patience: Duration) -> Result<UnixStream, String> {
        let socket = self.socket.as_deref().ok_or("XDG_RUNTIME_DIR is not set")?;
        let deadline = Instant::now() + patience;
        loop {
            match UnixStream::connect(socket) {
                Ok(stream) => return Ok(stream),
                Err(_) if Instant::now() >= deadline => return Err(ABSENT.into()),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
            if self.lock().closed {
                return Err(ABSENT.into());
            }
        }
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

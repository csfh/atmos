//! The connection to the atmosd service, kept by one thread.

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rune::Waker;
use serde::Deserialize;
use serde_json::json;

use crate::paths::UNIT;
use crate::service;

use super::{CATALOGUE, Chart, History, Metric, Place, Reading};

/// How long a started atmosd has to open its socket.
const STARTUP: Duration = Duration::from_secs(2);
/// The wait before trying again. An atmosd from an older build needs about as long to notice that
/// it was replaced.
const RETRY: Duration = Duration::from_secs(5);
/// How often atmosd says it is alive.
const PULSE: Duration = Duration::from_secs(5);

/// The ids of requests, which their answers carry.
const WATCH: u32 = 1;
const CHART: u32 = 2;
const COLLECT: u32 = 3;

pub enum News {
    Reading(Metric, Reading),
    History(Metric, Result<History, String>),
    /// Readings have stopped, and why.
    Lost(String),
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
    /// The chart of the open page, asked for again on every connection.
    chart: Option<&'static Chart>,
    /// The open connection. Taking it out before closing marks the end as intended.
    stream: Option<UnixStream>,
    news: Vec<News>,
    closed: bool,
}

impl Link {
    pub fn start(place: Place, waker: Waker) -> Link {
        let shared = Arc::new(Shared { place, waker, inner: Mutex::default(), changed: Condvar::new() });
        let own = shared.clone();
        std::thread::Builder::new().name("atmosd".into()).spawn(move || own.run()).expect("start the atmosd thread");
        Link(shared)
    }

    pub fn want(&self, metrics: &[Metric]) {
        let mut inner = self.0.lock();
        inner.want = metrics.to_vec();
        if metrics.is_empty() {
            inner.chart = None;
            inner.hang_up();
        } else if let Some(stream) = &inner.stream {
            // A failed write shows up as the end of the connection.
            let _ = watch(stream, metrics);
        }
        self.0.changed.notify_all();
    }

    /// Asks for a chart. The answer is `News::History`.
    pub fn chart(&self, chart: Option<&'static Chart>) {
        let mut inner = self.0.lock();
        inner.chart = chart;
        if let (Some(stream), Some(chart)) = (&inner.stream, chart) {
            let _ = ask_chart(stream, chart);
        }
    }

    pub fn collect(&self, on: bool) {
        if let Some(stream) = &self.0.lock().stream {
            let _ = send(stream, &json!({"id": COLLECT, "op": "metrics.collect", "value": on}));
        }
    }

    pub fn take(&self) -> Vec<News> {
        std::mem::take(&mut self.0.lock().news)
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
    /// the queue holds at most one reading per metric, one history and one loss.
    fn push(&mut self, news: News) {
        self.news.retain(|old| match (old, &news) {
            (News::Reading(a, _), News::Reading(b, _)) => a != b,
            (News::History(..), News::History(..)) | (News::Lost(_), News::Lost(_)) => false,
            _ => true,
        });
        self.news.push(news);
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
        loop {
            let waited = self.changed.wait_while(self.lock(), |i| !i.closed && i.want.is_empty());
            if waited.unwrap_or_else(PoisonError::into_inner).closed {
                return;
            }
            let Err(reason) = self.open().and_then(|stream| self.follow(stream)) else {
                continue; // hung up on purpose
            };
            self.post(News::Lost(reason));
            drop(self.changed.wait_timeout_while(self.lock(), RETRY, |i| i.wanted()));
        }
    }

    /// Connects, starting atmosd when nothing answers.
    fn open(&self) -> Result<UnixStream, String> {
        let socket = self.place.socket.as_deref().ok_or("XDG_RUNTIME_DIR is not set")?;
        if let Ok(stream) = UnixStream::connect(socket) {
            return Ok(stream);
        }
        let atmosd = self.place.atmosd.as_deref().ok_or("atmosd was not found")?;
        let mut ways = if self.place.unit { &[Way::Service, Way::Unit, Way::Direct][..] } else { &[Way::Direct] }.iter();
        let mut next = || {
            let mut failed = None;
            for way in ways.by_ref() {
                match start(atmosd, socket, self.place.state.as_deref(), way) {
                    Ok(child) => return Ok(child),
                    Err(e) => failed = Some(format!("atmosd did not start: {e}")),
                }
            }
            Err(failed.unwrap_or("atmosd stopped as it started. Reinstall Atmos, or run `just build` in its source".into()))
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
                break Err("atmosd did not answer".to_string());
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
            if let Some(chart) = inner.chart {
                let _ = ask_chart(&stream, chart);
            }
            inner.stream = Some(stream);
        }
        let reason = self.read(BufReader::new(reader));
        match self.lock().stream.take() {
            Some(_) => Err(reason),
            None => Ok(()),
        }
    }

    /// Reads lines until the connection ends, and says why it did.
    fn read(&self, mut lines: BufReader<UnixStream>) -> String {
        let mut line = String::new();
        loop {
            // atmosd sends every reading, failed ones too, and a pulse, so silence means it hangs.
            let beat = self.lock().want.iter().filter_map(|m| m.every()).min();
            let quiet = beat.map_or(PULSE * 3, |beat| (beat * 3).clamp(PULSE, PULSE * 3));
            let _ = lines.get_ref().set_read_timeout(Some(quiet));
            line.clear();
            match lines.read_line(&mut line) {
                Ok(0) => return "atmosd stopped".into(),
                Ok(_) => {}
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return "atmosd stopped answering".into();
                }
                Err(e) => return format!("lost atmosd: {e}"),
            }
            match parse(&line) {
                Message::Reading(metric, reading) => self.post(News::Reading(metric, reading)),
                Message::History(found) => {
                    let chart = self.lock().chart;
                    if let Some(chart) = chart {
                        self.post(News::History(chart.metric, found));
                    }
                }
                Message::Restarting => drop(self.lock().stream.take()),
                Message::Other => {}
                Message::Fault(reason) => return reason,
            }
        }
    }
}

/// How atmosd can be started, best first. Under systemd it lives outside the app's control group,
/// which is emptied when the app ends, and comes back after a crash. The child is then a command
/// that ends at once.
enum Way {
    /// The login service, if it is installed.
    Service,
    /// A unit for this session.
    Unit,
    Direct,
}

fn start(atmosd: &Path, socket: &Path, state: Option<&Path>, way: &Way) -> std::io::Result<Child> {
    let atmosd = atmosd.canonicalize()?;
    let mut command = match way {
        Way::Service => {
            if service::installed().is_err() {
                return Err(ErrorKind::NotFound.into());
            }
            let mut systemctl = Command::new("systemctl");
            systemctl.args(["--user", "start", UNIT]);
            return quiet(&mut systemctl).spawn();
        }
        Way::Unit => {
            let mut run = Command::new("systemd-run");
            run.args(["--user", "--quiet", "--collect", "--service-type=exec", "--property=Restart=on-failure"])
                .args(["--setenv=PATH", "--unit", UNIT, "--"])
                .arg(atmosd);
            run
        }
        Way::Direct => Command::new(atmosd),
    };
    if let Some(state) = state {
        command.arg("--state").arg(state);
    }
    command.arg("--socket").arg(socket).arg("daemon").current_dir("/");
    // Ctrl-C in this window's terminal must not take it from the other windows.
    quiet(&mut command).process_group(0).spawn()
}

fn quiet(command: &mut Command) -> &mut Command {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

fn watch(stream: &UnixStream, metrics: &[Metric]) -> std::io::Result<()> {
    let names: Vec<_> = metrics.iter().map(|m| m.name()).collect();
    send(stream, &json!({"id": WATCH, "op": "metrics.watch", "names": names}))
}

fn ask_chart(stream: &UnixStream, chart: &Chart) -> std::io::Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    let body = json!({
        "id": CHART, "op": "metrics.history", "names": [chart.metric.name()],
        "since": now - chart.span_ms, "until": now, "points": chart.points,
    });
    send(stream, &body)
}

fn send(mut stream: &UnixStream, body: &serde_json::Value) -> std::io::Result<()> {
    stream.write_all(format!("{body}\n").as_bytes())
}

enum Message {
    Reading(Metric, Reading),
    History(Result<History, String>),
    /// atmosd is about to become a newer build.
    Restarting,
    Other,
    /// The two sides can't work together.
    Fault(String),
}

fn parse(line: &str) -> Message {
    #[derive(Deserialize)]
    struct Line {
        id: Option<u32>,
        event: Option<String>,
        ok: Option<bool>,
        #[serde(default)]
        result: serde_json::Value,
        error: Option<Error>,
    }
    #[derive(Deserialize)]
    struct Error {
        message: String,
    }
    let Ok(mut line) = serde_json::from_str::<Line>(line) else {
        return Message::Fault("atmosd sent something unreadable".into());
    };
    match line.event.as_deref() {
        Some("hello") if line.result["catalogue"] != CATALOGUE => {
            Message::Fault("atmosd is from a different build. Reopen Atmos. If that doesn't help, run `atmos install`".into())
        }
        Some("metric") => {
            let metric = line.result["name"].as_str().and_then(Metric::from_name);
            match (metric, serde_json::from_value(line.result)) {
                (Some(metric), Ok(reading)) => Message::Reading(metric, reading),
                (None, _) => Message::Other,
                (_, Err(e)) => Message::Fault(format!("atmosd sent an unreadable reading: {e}")),
            }
        }
        Some("restarting") => Message::Restarting,
        None if line.ok == Some(false) => {
            let reason = line.error.map_or_else(|| "atmosd refused".into(), |e| e.message);
            match line.id {
                Some(CHART) => Message::History(Err(reason)),
                // The switch shows what atmosd reports, so it simply doesn't move.
                Some(COLLECT) => Message::Other,
                _ => Message::Fault(reason),
            }
        }
        None if line.id == Some(CHART) => {
            Message::History(serde_json::from_value(line.result["history"].take()).map_err(|e| e.to_string()))
        }
        _ => Message::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::State;

    fn reading(at: i64) -> News {
        News::Reading(Metric::CpuUsage, Reading { state: State::Ok, at, ..Reading::default() })
    }

    #[test]
    fn uncollected_news_does_not_pile_up() {
        let mut inner = Inner::default();
        for at in 0..5000 {
            inner.push(reading(at));
            inner.push(News::Reading(Metric::CpuThreadUsage, Reading::default()));
            inner.push(News::Lost("gone".into()));
        }
        assert_eq!(inner.news.len(), 3);
        assert!(matches!(inner.news.last(), Some(News::Lost(_))));

        // A reading after a loss is what counts.
        inner.push(reading(9000));
        assert!(matches!(inner.news.last(), Some(News::Reading(Metric::CpuUsage, r)) if r.at == 9000));
        assert_eq!(inner.news.len(), 3);
    }
}

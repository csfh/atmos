//! What the atmosd service reports. Which metrics exist, with their units and table rows, is
//! generated from the Go definitions, so a name can't be misspelt here.
//!
//! [`Feed`] is the window's side. A thread holds the connection: it starts atmosd when none is
//! running, asks for what the open hub shows and wakes the window when a reading lands. Changes go
//! the same way, and each is answered once atmosd has read the machine back.

mod generated;
mod link;
pub mod wire;

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::Waker;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::hub::Hub;
use crate::state::Lever;
use crate::{pages, paths};
pub use generated::*;
use link::{Link, News};

/// A row of a table metric. The generated structs implement it.
pub trait Row: DeserializeOwned {
    const METRIC: Metric;
}

impl Action {
    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.iter().copied().find(|action| action.name() == name)
    }
}

impl Metric {
    pub fn from_name(name: &str) -> Option<Metric> {
        Metric::ALL.iter().copied().find(|m| m.name() == name)
    }

    /// Whether two values of it are the same. A level may be read a little off from where it was set.
    pub fn alike(self, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => {
                (a - b).abs() < self.range().map_or(0.001, |(_, _, step)| step / 2.0)
            }
            _ => a == b,
        }
    }

    /// A value as the window writes it.
    pub fn format(self, value: &Value) -> String {
        match (value, self.unit()) {
            (Value::Number(v), Some(unit)) => unit.format(*v),
            (Value::Number(v), None) => v.to_string(),
            (Value::Flag(on), _) if self == Metric::CaptureRecording => {
                if *on { "Recording" } else { "Not recording" }.into()
            }
            (Value::Flag(on), _) => if *on { "On" } else { "Off" }.into(),
            (Value::Text(text), _) => text.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Flag(bool),
    Text(String),
}

impl Unit {
    /// A value as the window writes it. Every page formats through this.
    pub fn format(self, value: f64) -> String {
        match self {
            Unit::Percent => format!("{value:.0}%"),
            Unit::Bytes => size(value, 1024.0),
            Unit::BytesPerSecond => format!("{}/s", storage(value)),
            Unit::Celsius => format!("{value:.0} °C"),
            Unit::Hertz if value >= 1e9 => format!("{:.2} GHz", value / 1e9),
            Unit::Hertz if value >= 1e6 => format!("{:.0} MHz", value / 1e6),
            Unit::Hertz => format!("{value:.0} Hz"),
            Unit::Watts => format!("{value:.1} W"),
            Unit::Rpm => format!("{value:.0} RPM"),
            Unit::Seconds => duration(value),
            Unit::Milliseconds if value < 10.0 => format!("{value:.1} ms"),
            Unit::Milliseconds => format!("{value:.0} ms"),
            Unit::Count => grouped(value),
            Unit::Volts => format!("{value:.2} V"),
            Unit::Pixels => format!("{value:.0} px"),
            Unit::Points => format!("{value:.0} pt"),
            Unit::Kelvin => format!("{value:.0} K"),
            Unit::PerSecond => format!("{value:.0}/s"),
            Unit::BitsPerSecond if value >= 1e9 => format!("{:.1} Gbit/s", value / 1e9),
            Unit::BitsPerSecond => format!("{:.1} Mbit/s", value / 1e6),
            Unit::Factor => format!("{}", (value * 100.0).round() / 100.0),
            Unit::Moment => since(value),
        }
    }
}

/// A count, with its digits in threes from five on: `100`, `4096`, `524,288`.
fn grouped(value: f64) -> String {
    let digits = format!("{value:.0}");
    let first = usize::from(digits.starts_with('-'));
    if digits.len() - first < 5 {
        return digits;
    }
    let mut out = String::new();
    for (i, c) in digits.char_indices() {
        if i > first && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How much a drive or a file holds. As on the label of a drive, a kilobyte is 1000 bytes, and so it is for
/// speeds. In memory, which is [`Unit::Bytes`], it is 1024: a module of 16 GB says so too.
pub fn storage(value: f64) -> String {
    size(value, 1000.0)
}

/// The size of something that keeps it, such as a drive: `4 TB`, as on its label, and not `4.0 TB`. A decimal
/// that says nothing is only there to keep the width of a reading.
pub fn whole(size: String) -> String {
    size.replacen(".0 ", " ", 1)
}

/// With a decimal up to 100, where it still tells something: `1.5 KB`, `250 MB`. Never with more
/// than three digits, so that a reading keeps its width and the larger of two looks larger.
fn size(value: f64, thousand: f64) -> String {
    let (mut value, mut unit) = (value, "B");
    for larger in ["KB", "MB", "GB", "TB"] {
        // What rounds to 1000 is about one of the next.
        if value < 999.5 {
            break;
        }
        (value, unit) = (value / thousand, larger);
    }
    let decimals = usize::from(unit != "B" && value < 99.95);
    format!("{value:.decimals$} {unit}")
}

/// The two largest parts of a time: `45 s`, `5 min`, `1 h 20 min`, `3 d 4 h`.
fn duration(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    let parts = [(s / 86_400, "d"), (s % 86_400 / 3600, "h"), (s % 3600 / 60, "min"), (s % 60, "s")];
    let first = parts.iter().position(|(n, _)| *n > 0).unwrap_or(3);
    let shown = parts[first..].iter().take(2).filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n} {unit}"));
    let shown: Vec<_> = shown.collect();
    if shown.is_empty() { "0 s".into() } else { shown.join(" ") }
}

/// From here on a time is told in months: nobody knows how long 412 days are.
const MONTHS: f64 = 60.0 * 86_400.0;

/// A long time in one word people know: `5 hours`, `20 days`, `16 months`, `3 years`.
pub fn span(seconds: f64) -> String {
    let days = seconds.max(0.0) / 86_400.0;
    // Only what has passed counts: almost three years are two.
    let (n, unit) = match days {
        d if d < 2.0 => (d * 24.0, "hour"),
        d if seconds < MONTHS => (d, "day"),
        d if d < 730.5 => (d / 30.4375, "month"),
        d => (d / 365.25, "year"),
    };
    let n = (n + 1e-6).floor();
    format!("{n:.0} {unit}{}", if n == 1.0 { "" } else { "s" })
}

/// How long ago a moment was, in Unix milliseconds.
fn since(moment: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let ago = now - moment / 1000.0;
    // One part is enough here.
    let one = |s: f64| duration(s).split(' ').take(2).collect::<Vec<_>>().join(" ");
    match ago {
        a if a < -1.0 => format!("in {}", one(-a)),
        a if a < 60.0 => "Just now".into(),
        a if a < MONTHS => format!("{} ago", one(a)),
        a => format!("{} ago", span(a)),
    }
}

/// How much a reading can be trusted. atmosd never sends a value it did not read.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ok,
    /// Nothing has been read yet.
    #[default]
    Pending,
    /// The values are the last good ones; reading them has failed since.
    Stale,
    /// This machine doesn't have it.
    Unavailable,
    /// atmosd isn't allowed to read it.
    Denied,
    Failed,
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
pub struct Reading {
    pub state: State,
    /// Why the state isn't `Ok`.
    pub reason: Option<String>,
    /// When it was read, in Unix milliseconds. 0 when it never was.
    #[serde(default)]
    pub at: i64,
    /// By item, such as a thread number. A metric with one value has the key `""`.
    #[serde(default)]
    pub values: BTreeMap<String, Value>,
    /// A table's rows; see [`Feed::table`].
    #[serde(default)]
    pub rows: Vec<Json>,
    /// What a choice offers on this machine.
    #[serde(default)]
    pub options: Vec<Offered>,
}

/// One option of a choice, and what to call it.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct Offered {
    pub value: String,
    pub label: String,
    /// The file of its icon, if it has one.
    #[serde(default)]
    pub icon: String,
    /// Other names of it, which a search finds it by, with ", " between them.
    #[serde(default)]
    pub also: String,
    /// What tells more of it, below its label.
    #[serde(default)]
    pub about: String,
}

impl Offered {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Offered {
        Offered {
            value: value.into(),
            label: label.into(),
            icon: String::new(),
            also: String::new(),
            about: String::new(),
        }
    }
}

impl Reading {
    /// The value of a metric that has only one.
    pub fn value(&self) -> Option<&Value> {
        self.values.get("")
    }

    pub fn number(&self) -> Option<f64> {
        match self.value() {
            Some(Value::Number(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn flag(&self) -> Option<bool> {
        match self.value() {
            Some(Value::Flag(on)) => Some(*on),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self.value() {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// The numbers by item.
    pub fn numbers(&self) -> impl Iterator<Item = (&str, f64)> {
        self.values.iter().filter_map(|(key, value)| match value {
            Value::Number(v) => Some((key.as_str(), *v)),
            _ => None,
        })
    }

    /// The values of a metric whose items are numbered, in number order. As text, 10 sorts
    /// before 2.
    pub fn by_number(&self) -> Vec<(u32, f64)> {
        let mut out: Vec<_> = self
            .values
            .iter()
            .filter_map(|(key, value)| match value {
                Value::Number(v) => Some((key.parse().ok()?, *v)),
                _ => None,
            })
            .collect();
        out.sort_unstable_by_key(|&(n, _)| n);
        out
    }

    /// Whether it says the same, whenever each was read.
    fn same(&self, other: &Reading) -> bool {
        let Reading { state, reason, at: _, values, rows, options } = self;
        (state, reason, values, rows, options)
            == (&other.state, &other.reason, &other.values, &other.rows, &other.options)
    }

    /// Whether it was right when atmosd was last heard of.
    pub fn current(&self) -> bool {
        self.state == State::Ok || self.state == State::Stale && self.reason.is_none()
    }

    /// Notes that atmosd is gone. What was read stays, and what it said about the rest is still the
    /// best there is to say. The reason is not of this reading: [`Feed::lost`] has it.
    fn lose(&mut self) {
        if self.state == State::Ok {
            self.state = State::Stale;
        }
    }
}

/// How a metric went over time. A step without a point was not recorded.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct History {
    /// The time asked for, in Unix milliseconds.
    pub from: i64,
    pub to: i64,
    pub step_ms: i64,
    /// By item: when a step begins, then its average, minimum and maximum.
    pub points: BTreeMap<String, Vec<[f64; 4]>>,
}

impl History {
    /// Whether it is as long as this chart.
    fn fits(&self, chart: &Chart) -> bool {
        (self.to - self.from - chart.span_ms).abs() < 1000
    }
}

/// What a page charts, and how it is asked for again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chart {
    pub metric: Metric,
    /// How far back it goes, in milliseconds, and in how many steps.
    pub span_ms: i64,
    pub points: u32,
}

impl Chart {
    /// Seconds between asking for it again: about one step.
    fn every(&self) -> f64 {
        (self.span_ms as f64 / 1000.0 / f64::from(self.points.max(1))).clamp(10.0, 120.0)
    }
}

/// An action with its arguments.
#[derive(Clone, PartialEq, Debug)]
pub struct Call {
    pub action: Action,
    pub args: Vec<(&'static str, Json)>,
}

impl Call {
    pub fn new(action: Action) -> Call {
        Call { action, args: Vec::new() }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Json>) -> Call {
        self.args.retain(|(had, _)| *had != name);
        self.args.push((name, value.into()));
        self
    }

    /// How atmosd is asked for it.
    pub fn request(&self) -> Json {
        let args: serde_json::Map<_, _> = self.args.iter().map(|(name, v)| (name.to_string(), v.clone())).collect();
        json!({"op": "actions.run", "key": self.action.name(), "value": args})
    }

    /// What tells it apart from the same action on another item: its first argument, or all of
    /// them when that isn't the name of anything. A service can be there twice, the user's own and
    /// the system's. A file that is chosen for a button is no part of it: its row was there before.
    pub fn key(&self) -> String {
        let has_a_row = matches!(
            self.action,
            Action::AccountsSetPicture
                | Action::AppearanceAddWallpaper
                | Action::DiagnosticsSave
                | Action::HooksAdd
                | Action::IdleDrawScreensaver
                | Action::OmafileSave
                | Action::OmafileUse
        );
        if has_a_row {
            return self.action.name().into();
        }
        match &self.args[..] {
            [(_, Json::String(item)), rest @ ..] => {
                let own = rest.iter().any(|(name, value)| *name == "user" && *value == true);
                format!("{} {item}{}", self.action.name(), if own { " of the user" } else { "" })
            }
            args => args.iter().fold(self.action.name().to_string(), |key, (_, value)| format!("{key} {value}")),
        }
    }

    /// What this changes for the switch or a picker of a row, and nothing for all else. It is the same for all that
    /// can be chosen there.
    pub fn subject(&self) -> Option<String> {
        let (_, of) = self.args.first()?;
        Some(match self.action {
            Action::AgentsConnect
            | Action::AppsSetStartup
            | Action::AudioMuteProgram
            | Action::BarSetWidget
            | Action::DiagnosticsNotifyCrashes
            | Action::NetworkVpn
            | Action::DisplaysSetMode
            | Action::DisplaysSetScale
            | Action::DisplaysSetRotation
            | Action::DockMove => self.key(),
            // One of the same name may be the user's own.
            Action::ServicesEnable | Action::ServicesDisable => format!("services at start {:?}", self.args),
            // Its file has another name while it is off.
            Action::HooksSet => format!("hook {}", of.as_str()?.trim_end_matches(".sample")),
            Action::WorkspacesSetLayout => format!("layout {of}"),
            Action::WorkspacesAssign | Action::WorkspacesRelease => format!("workspace {of}"),
            // There is one menu for all of them.
            Action::DockPin => self.action.name().into(),
            _ => return None,
        })
    }

    /// For what flips the switch of a row: whether that is on then.
    pub fn turns_on(&self) -> bool {
        match self.action {
            Action::ServicesEnable => true,
            Action::ServicesDisable => false,
            _ => matches!(self.args.last(), Some((_, Json::Bool(true)))),
        }
    }

    /// For what flips the switch of a row: what flips it back once that is done.
    pub fn opposite(&self) -> Call {
        let mut call = self.clone();
        match self.action {
            Action::ServicesEnable => call.action = Action::ServicesDisable,
            Action::ServicesDisable => call.action = Action::ServicesEnable,
            // On which display it was isn't known here.
            Action::WorkspacesRelease => {}
            _ => {
                let on = self.turns_on();
                // The file of a hook has another name while it is off.
                if let (Action::HooksSet, Some((_, Json::String(path)))) = (self.action, call.args.first_mut()) {
                    *path = if on { path.trim_end_matches(".sample").into() } else { format!("{path}.sample") };
                }
                if let Some((_, last)) = call.args.last_mut() {
                    *last = json!(!on);
                }
            }
        }
        call
    }
}

/// Why something wasn't even asked for, while atmosd is gone and once it is back.
pub const UNSENT: [&str; 2] = ["not connected to the Atmos service", "the Atmos service was not connected"];

/// How long after a change the rows that it is about are read again at most.
const READ_AGAIN: Duration = Duration::from_secs(2);

/// How a change or an action is going.
#[derive(Clone, PartialEq, Debug)]
pub enum Work {
    Busy,
    /// What atmosd had to say, which may be nothing.
    Done(String),
    /// Some of it was done, and some wasn't: what atmosd says of both.
    Partly(String),
    Failed(String),
}

/// A request whose answer is still to come.
struct Job {
    key: String,
    /// The setting it changes, and to what.
    sets: Option<(Metric, Value)>,
}

/// What was asked for with the switch or a picker of a row, until the row is read again.
struct Asked {
    subject: String,
    call: Call,
    /// When atmosd said that it is done.
    done: Option<Instant>,
}

/// What a setting is to be.
#[derive(Clone, PartialEq, Debug)]
pub enum To {
    Set(Metric, Value),
    Level(Lever, f64),
    /// The switch or picker of a row, on this page, and what the row is called.
    Row(Call, Hub, String),
}

/// One end of a change: how it was before, or how it is since.
#[derive(Clone, PartialEq, Debug)]
pub struct End {
    pub to: To,
    /// What the value is called, or the display it is of, if that has a name. Another page doesn't
    /// know it. Of a row, it is all there is to say once it is so again.
    pub name: Option<String>,
}

/// A change that can be taken back, or made again.
struct Made {
    /// The last request about it.
    id: u32,
    key: String,
    was: End,
    now: End,
    at: Instant,
    /// Whether that request makes it again.
    again: bool,
}

/// The latest reading of every metric being watched, and the changes under way. The default is not
/// connected, so a test that builds an `AppState` never starts or reaches atmosd.
#[derive(Default)]
pub struct Feed {
    /// Each is replaced or copied to change it, so one that is held elsewhere stays as it was.
    readings: BTreeMap<Metric, Rc<Reading>>,
    /// What was read last of those that aren't watched now. A page that is opened again shows it at once.
    kept: BTreeMap<Metric, Rc<Reading>>,
    /// The watched ones that are still what was kept.
    dated: BTreeSet<Metric>,
    /// What was read of sound while that is started again, which shows once it has been.
    held: BTreeMap<Metric, Reading>,
    /// The open charts, or why there is none.
    history: BTreeMap<Metric, Result<History, String>>,
    charts: Vec<Chart>,
    /// What has arrived of another time span, until all of it is there.
    coming: BTreeMap<Metric, Result<History, String>>,
    /// The charts that were open before, as they were then.
    kept_charts: BTreeMap<Metric, History>,
    /// What [`Feed::look_back`] asked for, once it is there.
    past: Option<History>,
    /// When to ask for the charts again, on Rune's clock.
    charts_due: f64,
    jobs: BTreeMap<u32, Job>,
    last_job: u32,
    work: BTreeMap<String, Work>,
    asked: Vec<Asked>,
    /// What was changed in this window, the latest last.
    made: Vec<Made>,
    /// What was taken back since, the latest last.
    unmade: Vec<Made>,
    /// What each setting was last asked to be, whatever came of it.
    tried: BTreeMap<Metric, Value>,
    /// What a setting is about to be, which isn't asked for yet.
    pub ahead: Option<(Metric, Value)>,
    /// Whether what arrived last had been waited for, with placeholders where it is now.
    pub awaited: bool,
    /// Whether [`Feed::put`] has put in a reading since.
    given: bool,
    /// Why atmosd isn't there.
    lost: Option<String>,
    /// Whether somebody asked to look for it again, and there is no answer yet.
    retrying: bool,
    /// Whether somebody had atmosd end, and it isn't back yet.
    restarting: bool,
    link: Option<Link>,
    /// Without a connection, what would have been sent.
    pub unsent: Vec<Json>,
}

/// Where atmosd is and lives. Without a `state` directory it keeps no history.
pub struct Place {
    pub socket: Option<PathBuf>,
    pub atmosd: Option<PathBuf>,
    pub state: Option<PathBuf>,
    /// Start atmosd through systemd, as the installed service or a unit of its own, so that it isn't stopped along with the app.
    pub unit: bool,
}

impl Feed {
    /// Lets this feed reach atmosd. `waker` is called when [`Feed::receive`] has news.
    pub fn connect(&mut self, waker: Waker) {
        let place =
            Place { socket: paths::socket(), atmosd: crate::paths::atmosd(), state: paths::state(), unit: true };
        self.connect_to(place, waker);
    }

    /// `connect` with a place of its own, for tests.
    pub fn connect_to(&mut self, place: Place, waker: Waker) {
        self.link = Some(Link::start(place, waker));
    }

    /// Lets a reading arrive as if atmosd had sent it.
    #[cfg(test)]
    pub fn arrives(&mut self, metric: Metric, reading: Reading) {
        self.link = Some(Link::told(vec![News::Reading(metric, reading)]));
    }

    /// Has exactly these charts, as they were when they were last open.
    pub fn open_charts(&mut self, charts: &[Chart]) {
        if self.charts != charts {
            for (metric, history) in std::mem::take(&mut self.history) {
                if charts.iter().any(|c| c.metric == metric) {
                    self.history.insert(metric, history);
                } else if let Ok(history) = history {
                    self.kept_charts.insert(metric, history);
                }
            }
            for chart in charts {
                if !self.history.contains_key(&chart.metric)
                    && let Some(history) = self.kept_charts.remove(&chart.metric).filter(|h| h.fits(chart))
                {
                    self.history.insert(chart.metric, Ok(history));
                }
            }
            self.charts = charts.to_vec();
            self.coming.clear();
            self.charts_due = 0.0;
        }
    }

    /// Keeps the charts of an open page current, and the others as they are.
    pub fn follow_charts(&mut self, charts: &[Chart], clock: f64) {
        self.open_charts(charts);
        let Some(link) = self.link.as_ref().filter(|_| clock >= self.charts_due && !self.charts.is_empty()) else {
            return;
        };
        self.charts_due = clock + self.charts.iter().map(Chart::every).fold(f64::MAX, f64::min);
        link.chart(&self.charts);
    }

    /// Asks once how a metric went lately, whatever is charted.
    pub fn look_back(&self, chart: &Chart) {
        if let Some(link) = &self.link {
            link.past(chart);
        }
    }

    pub fn take_past(&mut self) -> Option<History> {
        self.past.take()
    }

    /// The history of an open chart. None while it is on its way.
    pub fn history(&self, metric: Metric) -> Option<Result<&History, &str>> {
        self.history.get(&metric).map(|found| found.as_ref().map_err(String::as_str))
    }

    /// Changes a setting. Until atmosd answers, [`Feed::wanted`] is the new value.
    pub fn set(&mut self, metric: Metric, value: Value) {
        self.set_from(metric, self.value(metric).cloned(), value);
    }

    /// The same for one that isn't watched, by who knows what it is.
    pub fn set_from(&mut self, metric: Metric, was: Option<Value>, value: Value) {
        let ends = was.filter(|was| *was != value).map(|was| (self.end(metric, was), self.end(metric, value.clone())));
        self.put_back(metric, value);
        if let Some((was, now)) = ends {
            self.note(metric.name(), was, now);
        }
    }

    fn end(&self, metric: Metric, value: Value) -> End {
        let named = |o: &&Offered| matches!(&value, Value::Text(text) if *text == o.value);
        let name = self.get(metric).options.iter().find(named).map(|option| option.label.clone());
        End { to: To::Set(metric, value), name }
    }

    /// [`Feed::set`] without a way back, for what is one itself.
    pub fn put_back(&mut self, metric: Metric, value: Value) {
        let body = match (metric, &value) {
            // Whether to collect isn't the machine's, so it has a request of its own.
            (Metric::HistoryCollecting, _) => json!({"op": "metrics.collect", "value": value}),
            _ => json!({"op": "metrics.set", "key": metric.name(), "value": value}),
        };
        self.start(metric.name().to_string(), Some((metric, value)), body);
    }

    /// Notes how to take back what was just asked for under this key.
    pub fn note(&mut self, key: &str, was: End, now: End) {
        /// The steps of a slider that follow each other this fast are one change.
        const PAUSE: Duration = Duration::from_secs(2);
        /// Nobody goes back further one by one.
        const MOST: usize = 50;
        if self.work(key) != Some(&Work::Busy) {
            return;
        }
        // From here it goes another way than before.
        self.unmade.clear();
        let (id, at) = (link::JOBS + self.last_job, Instant::now());
        let slides = match &was.to {
            To::Set(metric, _) => metric.kind() == Kind::Level,
            To::Level(..) => true,
            To::Row(..) => false,
        };
        if let Some(last) = self.made.last_mut().filter(|last| slides && last.key == key && last.at.elapsed() < PAUSE) {
            (last.id, last.at, last.now, last.again) = (id, at, now, false);
            return;
        }
        if self.made.len() == MOST {
            self.made.remove(0);
        }
        self.made.push(Made { id, key: key.into(), was, now, at, again: false });
    }

    /// The latest change that can be taken back.
    pub fn last_made(&self) -> Option<u32> {
        self.made.last().map(|made| made.id)
    }

    /// Forgets the changes that only this would take back, as it is done in another way.
    pub fn forget_undo(&mut self, back: &Call) {
        self.made.retain(|made| !matches!(&made.was.to, To::Row(call, ..) if call == back));
    }

    /// Makes the latest change one with the one before it, if that is `first`.
    pub fn join(&mut self, first: Option<u32>) {
        if let [.., before, last] = &mut self.made[..]
            && Some(before.id) == first
            && before.key == last.key
        {
            last.was = before.was.clone();
            self.made.remove(self.made.len() - 2);
        }
    }

    /// What [`Feed::go`] would ask for.
    pub fn next(&self, forth: bool) -> Option<&End> {
        let all = if forth { &self.unmade } else { &self.made };
        all.iter().rev().map(|made| if forth { &made.now } else { &made.was }).find(|end| !self.is_so(end))
    }

    /// What says how the settings are now that would be taken back or made again next.
    pub fn turning(&self) -> impl Iterator<Item = Metric> {
        // Not the next that makes a difference: that is known only of what is followed.
        let ends = [self.made.last().map(|made| &made.now), self.unmade.last().map(|made| &made.was)];
        ends.into_iter().flatten().filter_map(|end| match &end.to {
            To::Set(metric, _) => Some(*metric),
            To::Level(lever, _) => Some(lever.told_in().0),
            To::Row(..) => None,
        })
    }

    /// Whether going there would change nothing.
    fn is_so(&self, end: &End) -> bool {
        matches!(&end.to, To::Set(metric, value) if self.value(*metric).is_some_and(|now| metric.alike(now, value)))
    }

    /// How it is now, where that isn't what a change made of it: a shortcut or another program was there since.
    /// None too where nobody knows, as on another page.
    fn since(&self, end: &End) -> Option<End> {
        match &end.to {
            To::Set(metric, value) => {
                let now = self.value(*metric).filter(|now| !metric.alike(now, value))?;
                Some(self.end(*metric, now.clone()))
            }
            To::Level(lever, value) => {
                let (table, column) = lever.told_in();
                let row = self.get(table).rows.iter().find(|row| row["name"] == *lever.item)?;
                let now = row[column].as_f64().filter(|now| (now - value).abs() >= 0.5)?;
                Some(End { to: To::Level(lever.clone(), now), name: end.name.clone() })
            }
            To::Row(..) => None,
        }
    }

    /// Goes back over the latest change that still makes a difference, or forth over the one that
    /// was taken back last. Says what to ask for, which has to be the next request, and how it was
    /// until then. That is where the opposite leads, also if it isn't what the change had made of it.
    pub fn go(&mut self, forth: bool) -> Option<(End, End)> {
        loop {
            let mut made = if forth { self.unmade.pop() } else { self.made.pop() }?;
            let (mut end, mut until) = (made.was.clone(), made.now.clone());
            if forth {
                std::mem::swap(&mut end, &mut until);
            }
            if self.is_so(&end) {
                continue;
            }
            // What a display was just asked for may be there already, though it failed.
            if let Some(now) = self.since(&until).filter(|now| now.to != end.to) {
                *if forth { &mut made.was } else { &mut made.now } = now.clone();
                until = now;
            }
            (made.id, made.again) = (link::JOBS + self.last_job + 1, forth);
            if forth { &mut self.made } else { &mut self.unmade }.push(made);
            return Some((end, until));
        }
    }

    /// Puts a change where it was before the request that has failed. What wasn't made at all is
    /// forgotten.
    fn missed(&mut self, id: u32) {
        if let Some(i) = self.unmade.iter().position(|made| made.id == id) {
            let made = self.unmade.remove(i);
            self.made.push(made);
        } else if let Some(i) = self.made.iter().position(|made| made.id == id) {
            let made = self.made.remove(i);
            if made.again {
                self.unmade.push(made);
            }
        }
    }

    pub fn run(&mut self, call: &Call) {
        // What can't be taken back by a key would seem to be, if that went on to an older change.
        let slides = call.action == Action::DisplaysSetBrightness;
        if !slides && (pages::deed(call.action).is_some() || call.action == Action::AtmosReset) {
            self.made.clear();
            self.unmade.clear();
        }
        self.change(call);
    }

    /// [`Feed::run`] for what can be taken back, or is that itself.
    pub fn change(&mut self, call: &Call) {
        // How it went when something else was done to the same thing is no news any more.
        let key = call.key();
        let split = |key: &str| {
            let (action, thing) = key.split_once(' ')?;
            Some((action.split('.').next()?.to_string(), thing.to_string()))
        };
        let same = split(&key);
        self.work.retain(|had, work| *work == Work::Busy || same.is_none() || split(had) != same);
        if let Some(subject) = call.subject() {
            self.asked.retain(|asked| asked.subject != subject);
            self.asked.push(Asked { subject, call: call.clone(), done: None });
        }
        self.start(key, None, call.request());
    }

    /// What was asked for last with the control of a row that this is one choice of. It shows that at once, and
    /// until the row is read again, which is a moment after atmosd has done it.
    pub fn asked(&self, choice: &Call) -> Option<&Call> {
        let subject = choice.subject()?;
        self.asked.iter().find(|asked| asked.subject == subject && self.counts(asked)).map(|asked| &asked.call)
    }

    /// All that [`Feed::asked`] would answer, the last one at the end.
    pub fn all_asked(&self) -> impl Iterator<Item = &Call> {
        self.asked.iter().filter(|asked| self.counts(asked)).map(|asked| &asked.call)
    }

    fn counts(&self, asked: &Asked) -> bool {
        match self.work(&asked.call.key()) {
            Some(Work::Busy) => true,
            Some(Work::Done(_)) => asked.done.is_some_and(|at| at.elapsed() < READ_AGAIN),
            _ => false,
        }
    }

    /// Forgets what was asked for of rows that have been read again by now, and says in how long the next one is.
    pub fn settle_asked(&mut self) -> (bool, Option<Duration>) {
        let all = std::mem::take(&mut self.asked);
        let had = all.len();
        self.asked = all.into_iter().filter(|asked| self.counts(asked)).collect();
        let next = self.asked.iter().filter_map(|asked| Some(READ_AGAIN.saturating_sub(asked.done?.elapsed()))).min();
        (self.asked.len() != had, next)
    }

    /// Puts what was asked for into a row, by its name, until it is read again.
    pub fn suppose(&mut self, table: Metric, name: &str, column: &str, value: f64) {
        let Some(reading) = self.readings.get_mut(&table) else { return };
        for row in Rc::make_mut(reading).rows.iter_mut().filter(|row| row["name"] == name) {
            row[column] = json!(value);
        }
    }

    /// Has atmosd read again what is shown, for somebody who comes back to the window. It leaves
    /// out what it read a moment ago and what takes a lot.
    pub fn refresh(&mut self) {
        let body = json!({"id": link::REFRESH, "op": "metrics.refresh"});
        match &self.link {
            // Without a connection everything is read once there is one.
            Some(link) => _ = link.send(&body),
            None => self.unsent.push(body),
        }
    }

    /// Settles a change that atmosd takes back by itself unless it is kept.
    pub fn settle_trial(&mut self, name: &str, keep: bool) {
        if !keep {
            // Its picker shows what it was again.
            self.asked.retain(|asked| asked.call.key() != name);
        }
        let op = if keep { "trials.keep" } else { "trials.undo" };
        self.start(format!("trial {name}"), None, json!({"op": op, "key": name}));
    }

    /// Forgets how settling went for the changes that are no longer on trial. The next one of the
    /// same setting has nothing to do with it.
    pub fn forget_trials(&mut self, open: &[AtmosTrialsRow]) {
        self.work.retain(|key, work| {
            let name = key.strip_prefix("trial ");
            *work == Work::Busy || name.is_none_or(|name| open.iter().any(|trial| trial.name == name))
        });
    }

    /// The number of the next request, which no other one has.
    pub fn next_job(&self) -> u32 {
        self.last_job + 1
    }

    fn start(&mut self, key: String, sets: Option<(Metric, Value)>, mut body: Json) {
        self.last_job += 1;
        if let Some((metric, value)) = &sets {
            self.tried.insert(*metric, value.clone());
        }
        let id = link::JOBS + self.last_job;
        body["id"] = json!(id);
        let sent = match &self.link {
            Some(link) => link.send(&body),
            None => {
                self.unsent.push(body);
                true
            }
        };
        if sent {
            self.jobs.insert(id, Job { key: key.clone(), sets });
            self.work.insert(key, Work::Busy);
        } else {
            // The banner over the page tells why.
            self.work.insert(key, Work::Failed(UNSENT[0].into()));
            self.missed(id);
        }
    }

    /// How the change with this key is going: a metric's name, or [`Call::key`].
    pub fn work(&self, key: &str) -> Option<&Work> {
        self.work.get(key)
    }

    /// How everything went that is over, by key.
    pub fn over(&self) -> impl Iterator<Item = (&String, &Work)> {
        self.work.iter().filter(|(_, work)| **work != Work::Busy)
    }

    /// The keys of what is under way.
    pub fn busy(&self) -> impl Iterator<Item = &str> {
        self.work.iter().filter(|(_, work)| **work == Work::Busy).map(|(key, _)| key.as_str())
    }

    /// Forgets how finished changes went, but for the ones to `keep`.
    pub fn tidy(&mut self, keep: impl Fn(&str) -> bool) {
        self.work.retain(|key, work| *work == Work::Busy || keep(key));
    }

    /// Says that something couldn't even be asked for.
    pub fn fail(&mut self, key: &str, reason: String) {
        self.work.insert(key.to_string(), Work::Failed(reason));
    }

    /// Says how something is that needed no change.
    pub fn finish(&mut self, key: &str, said: &str) {
        self.work.insert(key.to_string(), Work::Done(said.into()));
    }

    pub fn forget(&mut self, key: &str) {
        self.work.remove(key);
    }

    /// What the last change of this setting was to be, and how it is going.
    pub fn attempt(&self, metric: Metric) -> Option<(&Value, &Work)> {
        Some((self.tried.get(&metric)?, self.work(metric.name())?))
    }

    /// What a setting is being changed to.
    pub fn wanted(&self, metric: Metric) -> Option<&Value> {
        self.jobs.values().rev().find_map(|job| job.sets.as_ref().filter(|(m, _)| *m == metric).map(|(_, v)| v))
    }

    /// The value to show: the one that is about to be set, or being set, or the one last read.
    pub fn value(&self, metric: Metric) -> Option<&Value> {
        let ahead = self.ahead.as_ref().filter(|(of, _)| *of == metric).map(|(_, value)| value);
        ahead.or_else(|| self.wanted(metric)).or_else(|| self.get(metric).value())
    }

    pub fn flag(&self, metric: Metric) -> Option<bool> {
        match self.value(metric) {
            Some(Value::Flag(on)) => Some(*on),
            _ => None,
        }
    }

    pub fn number(&self, metric: Metric) -> Option<f64> {
        match self.value(metric) {
            Some(Value::Number(v)) => Some(*v),
            _ => None,
        }
    }

    /// How many threads the processor has: 32 of "16 cores, 32 threads".
    pub fn threads(&self) -> Option<u32> {
        let all = self.text(Metric::HardwareThreads)?;
        all.rsplit(", ").next()?.split(' ').next()?.parse().ok().filter(|n| *n > 0)
    }

    pub fn text(&self, metric: Metric) -> Option<&str> {
        match self.value(metric) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// Why there is no atmosd, once that is known.
    pub fn lost(&self) -> Option<&str> {
        self.lost.as_deref()
    }

    /// Whether anything was read yet.
    pub fn heard(&self) -> bool {
        self.readings.iter().any(|(metric, r)| r.state != State::Pending && !self.dated.contains(metric))
    }

    /// Looks for atmosd at once, rather than when it is time to.
    pub fn retry(&mut self) {
        self.retrying = true;
        if let Some(link) = &self.link {
            link.hurry();
        }
    }

    /// Has atmosd end. What keeps the connection starts it again. One that hangs can't be asked to.
    pub fn restart(&mut self) -> Result<(), String> {
        let body = json!({"id": link::REFRESH, "op": "daemon.stop"});
        match &self.link {
            Some(link) if self.hangs() => {
                link.end().map_err(|e| format!("The Atmos service can't be restarted: {e}"))?;
            }
            Some(link) => _ = link.send(&body),
            None => self.unsent.push(body),
        }
        self.restarting = true;
        Ok(())
    }

    /// Whether there is an atmosd that doesn't answer. Looking for it again doesn't help then.
    pub fn hangs(&self) -> bool {
        self.lost.as_deref() == Some(link::HANGS)
    }

    /// Whether another version was installed since this one was started, which only that one gets on with.
    pub fn updated(&self) -> bool {
        self.lost.as_deref() == Some(link::UPDATED)
    }

    /// Opens in a terminal what atmosd said lately. The window does that by itself, as it is of most
    /// use when atmosd is gone.
    pub fn show_log(&mut self) -> Result<(), String> {
        if self.link.is_none() {
            self.unsent.push(json!({"op": "log"}));
            return Ok(());
        }
        link::show_log().map_err(|e| match e.kind() {
            ErrorKind::NotFound => "The log can't be shown: Omarchy's command that opens a terminal is missing.".into(),
            _ => format!("The log can't be shown: {e}"),
        })
    }

    /// Whether it is gone because somebody had it end.
    pub fn restarting(&self) -> bool {
        self.restarting
    }

    pub fn retrying(&self) -> bool {
        self.retrying
    }

    /// Takes the answer to a request.
    pub fn answer(&mut self, id: u32, answer: Result<String, String>) {
        let Some(job) = self.jobs.remove(&id) else {
            return;
        };
        // A later change of the same thing is what counts.
        let latest = !self.jobs.values().any(|other| other.key == job.key);
        if let (Some((metric, value)), Ok(_)) = (job.sets, &answer)
            && latest
            && let Some(reading) = self.readings.get_mut(&metric)
        {
            // atmosd has read it back, and its reading may still be on the way.
            let reading = Rc::make_mut(reading);
            reading.values = [(String::new(), value)].into();
            reading.state = State::Ok;
        }
        // A VPN says something only if it isn't connected yet: it goes on in a terminal window.
        let goes_on = job.key.split(' ').next() == Some(Action::NetworkVpn.name());
        let goes_on = goes_on && answer.as_ref().is_ok_and(|said| !said.is_empty());
        if answer.is_err() || goes_on {
            self.missed(id);
        }
        if latest && goes_on {
            self.asked.retain(|asked| asked.call.key() != job.key);
        }
        if latest {
            if let Some(asked) = self.asked.iter_mut().find(|asked| asked.call.key() == job.key) {
                asked.done = Some(Instant::now());
            }
            self.work.insert(
                job.key,
                match answer {
                    Ok(said) => match pages::told_of_missed(&said) {
                        Some(told) => Work::Partly(told),
                        None => Work::Done(said),
                    },
                    Err(reason) => Work::Failed(reason),
                },
            );
        }
    }

    /// Whoever asked for this closed the prompt for the password. They know that it wasn't done, so
    /// there is nothing to say of it.
    pub fn dismissed(&mut self, id: u32) {
        let Some(job) = self.jobs.remove(&id) else { return };
        self.missed(id);
        if !self.jobs.values().any(|other| other.key == job.key) {
            self.work.remove(&job.key);
        }
    }

    /// Tells why this machine didn't have some of the metrics the last time. It is taken to be so still, until
    /// they are read: their pages would make room for them, only to close it again.
    pub fn expect(&mut self, missing: impl IntoIterator<Item = (Metric, String)>) {
        for (metric, reason) in missing {
            let reading = Reading { state: State::Unavailable, reason: Some(reason), ..Reading::default() };
            self.kept.insert(metric, reading.into());
        }
    }

    /// Watches exactly these. A metric that wasn't watched starts as it was read last, or else as pending.
    pub fn watch(&mut self, metrics: &[Metric]) {
        if self.readings.len() == metrics.len() && metrics.iter().all(|m| self.readings.contains_key(m)) {
            return;
        }
        for (metric, reading) in std::mem::take(&mut self.readings) {
            if metrics.contains(&metric) {
                self.readings.insert(metric, reading);
            } else if reading.state != State::Pending {
                self.kept.insert(metric, reading);
            }
        }
        self.dated.retain(|m| self.readings.contains_key(m));
        for &metric in metrics {
            self.readings.entry(metric).or_insert_with(|| {
                let kept = self.kept.remove(&metric);
                if kept.is_some() {
                    self.dated.insert(metric);
                    self.given = true;
                }
                kept.unwrap_or_default()
            });
        }
        if let Some(link) = &self.link {
            link.want(metrics);
        }
    }

    /// Takes in what has arrived. True when it says something new, and not only that a reading was
    /// taken again: most are the same as before, and drawing the page for them would be for nothing.
    pub fn receive(&mut self) -> bool {
        let news = self.link.as_ref().map(Link::take).unwrap_or_default();
        let mut changed = std::mem::take(&mut self.given);
        self.awaited = false;
        for item in news {
            match item {
                News::Reading(metric, reading) if self.holds(metric) => {
                    self.held.insert(metric, reading);
                }
                News::Reading(metric, reading) => changed |= self.take_in(metric, reading),
                News::History(metric, history) => {
                    // An answer about another span is late.
                    let asked = self.charts.iter().find(|c| c.metric == metric);
                    let fits = history.as_ref().map_or(true, |h| asked.is_some_and(|c| h.fits(c)));
                    if asked.is_some() && fits {
                        self.coming.insert(metric, history);
                    }
                }
                News::Past(history) => {
                    self.past = Some(history);
                    changed = true;
                }
                News::Answer(id, answer) => {
                    self.answer(id, answer);
                    changed = true;
                }
                News::Dismissed(id) => {
                    self.dismissed(id);
                    changed = true;
                }
                News::Connected => {
                    self.found();
                    self.retrying = false;
                    self.restarting = false;
                    changed = true;
                }
                News::Lost(reason) => {
                    changed = true;
                    self.outdate();
                    // The first time is what was asked for. After that it failed to start, or still hangs.
                    self.restarting &= reason != link::HANGS && (self.lost.is_none() || self.hangs());
                    self.lost = Some(reason);
                    self.retrying = false;
                }
                News::Dropped => {
                    changed |= !self.jobs.is_empty();
                    let unknown = "the Atmos service stopped before it answered, so this may not have happened";
                    for id in self.jobs.keys().copied().collect::<Vec<_>>() {
                        self.answer(id, Err(unknown.into()));
                    }
                }
            }
        }
        if !self.restarts_audio() {
            for (metric, reading) in std::mem::take(&mut self.held) {
                changed |= self.take_in(metric, reading);
            }
        }
        // The charts go over to another time span together. One by one, some would still show the old one.
        let old = |c: &Chart| matches!(self.history.get(&c.metric), Some(Ok(history)) if !history.fits(c));
        if !self.charts.iter().any(|c| old(c) && !self.coming.contains_key(&c.metric)) {
            for (metric, history) in std::mem::take(&mut self.coming) {
                self.awaited |= self.history.insert(metric, history).is_none();
                changed = true;
            }
        }
        changed
    }

    /// Takes in a reading, and says whether it is another. One can still arrive just after its hub closed.
    fn take_in(&mut self, metric: Metric, reading: Reading) -> bool {
        let Some(shown) = self.readings.get_mut(&metric) else { return false };
        if reading.state == State::Pending {
            // atmosd is still reading it, as after it was started again. What was there says more than that.
            return shown.state != State::Pending && self.dated.insert(metric);
        }
        let changed = !shown.same(&reading);
        self.awaited |= self.dated.remove(&metric) || shown.state == State::Pending;
        *shown = reading.into();
        changed
    }

    /// Whether what is read of this now has to wait. A page that was opened meanwhile shows what there is.
    fn holds(&self, metric: Metric) -> bool {
        self.restarts_audio() && metric.name().starts_with("audio.") && self.get(metric).state != State::Pending
    }

    /// Whether sound is on its way back. Until it is there are no speakers and no microphone for a moment.
    fn restarts_audio(&self) -> bool {
        self.work(Action::AudioRestart.name()) == Some(&Work::Busy)
    }

    /// Notes that atmosd is there.
    fn found(&mut self) {
        self.lost = None;
        for work in self.work.values_mut().filter(|work| matches!(work, Work::Failed(why) if why == UNSENT[0])) {
            *work = Work::Failed(UNSENT[1].into());
        }
    }

    /// Notes that atmosd is gone in all that was read. As it ends it takes back what is on trial, so
    /// there is nothing left to ask. If it has not ended, it says so again.
    fn outdate(&mut self) {
        let all = self.readings.values_mut().chain(self.kept.values_mut());
        all.for_each(|r| Rc::make_mut(r).lose());
        if let Some(trials) = self.readings.get_mut(&Metric::AtmosTrials) {
            Rc::make_mut(trials).rows.clear();
        }
    }

    /// Whether a metric is being watched.
    pub fn followed(&self, metric: Metric) -> bool {
        self.readings.contains_key(&metric)
    }

    /// Whether what there is of a metric was kept from before, and it isn't read again yet.
    pub fn is_dated(&self, metric: Metric) -> bool {
        self.dated.contains(&metric)
    }

    /// Whether a reading of a metric is on its way: there is none yet, or only what was kept.
    pub fn awaits(&self, metric: Metric) -> bool {
        self.get(metric).state == State::Pending || self.is_dated(metric) && self.lost.is_none()
    }

    /// The latest reading, pending when the metric isn't watched.
    pub fn get(&self, metric: Metric) -> &Reading {
        static PENDING: Reading = Reading {
            state: State::Pending,
            reason: None,
            at: 0,
            values: BTreeMap::new(),
            rows: Vec::new(),
            options: Vec::new(),
        };
        self.readings.get(&metric).map_or(&PENDING, Rc::as_ref)
    }

    /// The latest reading of a watched metric, to hold on to. Another one is in its place as soon as
    /// it says something else.
    pub fn held(&self, metric: Metric) -> Option<&Rc<Reading>> {
        self.readings.get(&metric)
    }

    /// The rows of a table, in atmosd's order. Whether they are current is in [`Feed::get`].
    pub fn table<R: Row>(&self) -> Vec<R> {
        self.get(R::METRIC).rows.iter().filter_map(|row| R::deserialize(row).ok()).collect()
    }

    /// Puts a reading in place, for tests.
    pub fn put(&mut self, metric: Metric, reading: Reading) {
        self.readings.insert(metric, reading.into());
        self.dated.remove(&metric);
        self.given = true;
    }

    /// Loses atmosd, or finds it again without a reason, for tests.
    pub fn lose(&mut self, reason: Option<&str>) {
        match reason {
            Some(_) => self.outdate(),
            None => self.found(),
        }
        self.lost = reason.map(Into::into);
        self.retrying = false;
    }

    /// Puts what was asked for in place, for tests.
    pub fn put_past(&mut self, history: History) {
        self.past = Some(history);
    }

    /// Puts a history in place, for tests.
    pub fn put_history(&mut self, metric: Metric, history: Result<History, String>) {
        self.history.insert(metric, history);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// atmosd first says of everything that it is still reading it. After it was started again a page would be
    /// empty for that long.
    #[test]
    fn what_was_read_stays_until_it_is_read_again() {
        const METRIC: Metric = Metric::InputSensitivity;
        let mut feed = Feed::default();
        feed.watch(&[METRIC]);
        let arrives = |feed: &mut Feed, state: State, value: Option<f64>| {
            let values = value.into_iter().map(|v| (String::new(), Value::Number(v))).collect();
            feed.arrives(METRIC, Reading { state, values, ..Reading::default() });
            (feed.receive(), feed.number(METRIC), feed.awaits(METRIC))
        };
        assert_eq!(arrives(&mut feed, State::Pending, None), (false, None, true));
        assert_eq!(arrives(&mut feed, State::Ok, Some(0.5)), (true, Some(0.5), false));
        feed.lose(Some("the Atmos service stopped"));
        feed.lose(None);
        assert_eq!(arrives(&mut feed, State::Pending, None), (true, Some(0.5), true));
        assert_eq!(arrives(&mut feed, State::Pending, None), (false, Some(0.5), true));
        assert_eq!(arrives(&mut feed, State::Ok, Some(0.25)), (true, Some(0.25), false));
    }

    /// While audio is started again there are no speakers for a moment. The page doesn't lose their settings for
    /// that, and says so afterwards if they are still missing.
    #[test]
    fn sound_stays_while_it_is_started_again() {
        const METRIC: Metric = Metric::AudioVolume;
        let mut feed = Feed::default();
        feed.watch(&[METRIC]);
        let arrives = |feed: &mut Feed, state: State, value: Option<f64>| {
            let values = value.into_iter().map(|v| (String::new(), Value::Number(v))).collect();
            feed.arrives(METRIC, Reading { state, values, ..Reading::default() });
            (feed.receive(), feed.number(METRIC), feed.get(METRIC).state)
        };
        feed.run(&Call::new(Action::AudioRestart));
        assert_eq!(arrives(&mut feed, State::Ok, Some(80.0)).1, Some(80.0), "nothing was there before");
        for (last, after) in [(Some(80.0), State::Ok), (None, State::Unavailable)] {
            feed.link = None;
            feed.run(&Call::new(Action::AudioRestart));
            assert_eq!(arrives(&mut feed, State::Unavailable, None), (false, Some(80.0), State::Ok));
            assert_eq!(arrives(&mut feed, after, last), (false, Some(80.0), State::Ok));
            feed.link = None;
            feed.finish(Action::AudioRestart.name(), "");
            assert_eq!((feed.receive(), feed.number(METRIC), feed.get(METRIC).state), (last.is_none(), last, after));
        }
    }

    #[test]
    fn long_times_are_told_in_months_and_years() {
        let hours =
            [(1.0, "1 hour"), (47.0, "47 hours"), (48.0, "2 days"), (900.0, "37 days"), (12_000.0, "16 months")];
        for (hours, want) in hours.into_iter().chain([(17_540.0, "2 years"), (26_000.0, "2 years")]) {
            assert_eq!(span(hours * 3600.0), want);
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
        for (days, want) in [(3.0, "3 d ago"), (59.0, "59 d ago"), (61.0, "2 months ago"), (412.0, "13 months ago")] {
            assert_eq!(Unit::Moment.format((now - days * 86_400.0) * 1000.0), want);
        }
    }

    #[test]
    fn units_are_written_one_way() {
        for (unit, value, want) in [
            (Unit::Percent, 12.4, "12%"),
            (Unit::Count, 60.0, "60"),
            (Unit::Count, 4096.0, "4096"),
            (Unit::Count, 524_288.0, "524,288"),
            (Unit::Count, -1_048_576.0, "-1,048,576"),
            (Unit::Bytes, 512.0, "512 B"),
            (Unit::Bytes, 106_744_881_152.0, "99.4 GB"),
            (Unit::Bytes, 0.0, "0 B"),
            (Unit::Bytes, 999.0, "999 B"),
            (Unit::Bytes, 1000.0, "1.0 KB"),
            (Unit::Bytes, 99.96 * 1024.0, "100 KB"),
            (Unit::Bytes, 999.4 * 1024.0, "999 KB"),
            (Unit::Bytes, 999.6 * 1024.0, "1.0 MB"),
            (Unit::Bytes, 1024.0 * 1024.0, "1.0 MB"),
            (Unit::Bytes, 5000.0 * 1024f64.powi(4), "5000 TB"),
            (Unit::BytesPerSecond, 1500.0, "1.5 KB/s"),
            (Unit::BytesPerSecond, 999.6e3, "1.0 MB/s"),
            (Unit::Hertz, 5_100_000_000.0, "5.10 GHz"),
            (Unit::Celsius, 41.6, "42 °C"),
            (Unit::Seconds, 0.0, "0 s"),
            (Unit::Seconds, 300.0, "5 min"),
            (Unit::Seconds, 4800.0, "1 h 20 min"),
            (Unit::Seconds, 86_460.0, "1 d"),
            (Unit::Factor, 1.25, "1.25"),
            (Unit::Factor, 2.0, "2"),
        ] {
            assert_eq!(unit.format(value), want);
        }
    }

    /// A drive has the size that is printed on it, and memory too, though they count differently.
    #[test]
    fn drives_and_memory_have_the_size_on_their_label() {
        assert_eq!(storage(4_000_787_030_016.0), "4.0 TB");
        assert_eq!(storage(1_000_204_886_016.0), "1.0 TB");
        assert_eq!(storage(512_110_190_592.0), "512 GB");
        assert_eq!(Unit::Bytes.format(16.0 * 1024f64.powi(3)), "16.0 GB");
        assert_eq!(whole(storage(4_000_787_030_016.0)), "4 TB");
        assert_eq!(whole(storage(2_143_281_152.0)), "2.1 GB");
        assert_eq!(whole(storage(500_107_862_016.0)), "500 GB");
    }

    /// Until every chart of another time span is there, all of them show the one before.
    #[test]
    fn the_charts_go_over_to_another_time_span_together() {
        const HOUR: i64 = 3_600_000;
        let charts =
            |span_ms| [Metric::CpuUsage, Metric::SystemLoad].map(|metric| Chart { metric, span_ms, points: 9 });
        let mut feed = Feed::default();
        let arrives = |feed: &mut Feed, metric, span: Result<i64, &str>| {
            let history = span.map(|to| History { from: 0, to, step_ms: 1, points: BTreeMap::new() });
            feed.link = Some(Link::told(vec![News::History(metric, history.map_err(String::from))]));
            let changed = feed.receive();
            let shown = [Metric::CpuUsage, Metric::SystemLoad]
                .map(|metric| feed.history(metric).map(|found| found.map(|h| h.to / HOUR).unwrap_or(-1)));
            (changed, shown)
        };
        // What isn't there yet is shown as it comes.
        feed.follow_charts(&charts(24 * HOUR), 0.0);
        assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (true, [Some(24), None]));
        assert_eq!(arrives(&mut feed, Metric::SystemLoad, Ok(24 * HOUR)), (true, [Some(24), Some(24)]));
        feed.follow_charts(&charts(HOUR), 0.0);
        assert_eq!(arrives(&mut feed, Metric::SystemLoad, Ok(HOUR)), (false, [Some(24), Some(24)]));
        // Late, and about a time span that nobody looks at any more.
        assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (false, [Some(24), Some(24)]));
        assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(HOUR)), (true, [Some(1), Some(1)]));
        // One that can't be read is there too. Half of a time span that was left again is forgotten.
        feed.follow_charts(&charts(24 * HOUR), 0.0);
        assert_eq!(arrives(&mut feed, Metric::SystemLoad, Err("no")), (false, [Some(1), Some(1)]));
        feed.follow_charts(&charts(HOUR), 0.0);
        assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(HOUR)), (true, [Some(1), Some(1)]));
        feed.follow_charts(&charts(24 * HOUR), 0.0);
        assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (false, [Some(1), Some(1)]));
        assert_eq!(arrives(&mut feed, Metric::SystemLoad, Err("no")), (true, [Some(24), Some(-1)]));
    }

    #[test]
    fn a_reading_has_the_type_atmosd_sent() {
        let read = |json: &str| serde_json::from_str::<Reading>(json).unwrap();
        let on = read(r#"{"name":"a","state":"ok","at":1,"values":{"":true}}"#);
        assert_eq!((on.flag(), on.number()), (Some(true), None));
        assert_eq!(Metric::BluetoothPowered.format(on.value().unwrap()), "On");
        let volume = read(r#"{"name":"a","state":"ok","at":1,"values":{"":65}}"#);
        assert_eq!(Metric::AudioVolume.format(volume.value().unwrap()), "65%");

        let mut feed = Feed::default();
        assert!(feed.table::<BluetoothDevicesRow>().is_empty());
        let rows = r#"{"state":"ok","at":1,"rows":[{"address":"1","name":"Headset","kind":"Headset","connected":true,"battery":80},
            {"address":"2","name":"Mouse","kind":"Mouse","connected":false}]}"#;
        feed.put(Metric::BluetoothDevices, read(rows));
        let rows = feed.table::<BluetoothDevicesRow>();
        assert_eq!((rows[0].battery, rows[1].battery, rows[1].name.as_str()), (Some(80.0), None, "Mouse"));
    }

    #[test]
    fn losing_atmosd_keeps_what_was_read() {
        let mut had = Reading {
            state: State::Ok,
            at: 1,
            values: [(String::new(), Value::Number(4.0))].into(),
            ..Reading::default()
        };
        let mut never = Reading::default();
        // A table with no rows was read all the same.
        let mut empty = Reading { state: State::Ok, at: 1, ..Reading::default() };
        // This machine still has none.
        let why = Some("no battery".to_string());
        let mut lacks = Reading { state: State::Unavailable, at: 1, reason: why.clone(), ..Reading::default() };
        [&mut empty, &mut had, &mut never, &mut lacks].into_iter().for_each(Reading::lose);
        assert_eq!(empty.state, State::Stale);
        assert_eq!((had.state, had.number(), &had.reason), (State::Stale, Some(4.0), &None));
        assert_eq!((never.state, never.value()), (State::Pending, None));
        assert_eq!((lacks.state, lacks.reason), (State::Unavailable, why));
    }
}

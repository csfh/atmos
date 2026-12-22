//! What the atmosd service reports. Which metrics exist, with their units and table rows, is
//! generated from the Go definitions, so a name can't be misspelt here.
//!
//! [`Feed`] is the window's side. A thread holds the connection: it starts atmosd when none is
//! running, asks for what the open hub shows and wakes the window when a reading lands. With
//! nothing to watch it hangs up; atmosd stays and goes on collecting history.

mod generated;
mod link;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rune::Waker;
use serde::Deserialize;
use serde::de::DeserializeOwned;

pub use generated::*;
use crate::paths;
use link::{Link, News};

/// A row of a table metric. The generated structs implement it.
pub trait Row: DeserializeOwned {
    const METRIC: Metric;
}

impl Metric {
    pub fn from_name(name: &str) -> Option<Metric> {
        Metric::ALL.iter().copied().find(|m| m.name() == name)
    }

    /// A value as the window writes it.
    pub fn format(self, value: &Value) -> String {
        match (value, self.unit()) {
            (Value::Number(v), Some(unit)) => unit.format(*v),
            (Value::Number(v), None) => v.to_string(),
            (Value::Flag(on), _) => if *on { "On" } else { "Off" }.into(),
            (Value::Text(text), _) => text.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Deserialize)]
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
            Unit::Bytes => bytes(value),
            Unit::BytesPerSecond => format!("{}/s", bytes(value)),
            Unit::Celsius => format!("{value:.0} °C"),
            Unit::Hertz if value >= 1e9 => format!("{:.2} GHz", value / 1e9),
            Unit::Hertz if value >= 1e6 => format!("{:.0} MHz", value / 1e6),
            Unit::Hertz => format!("{value:.0} Hz"),
            Unit::Watts => format!("{value:.1} W"),
            Unit::Rpm => format!("{value:.0} RPM"),
            Unit::Seconds => format!("{value:.0} s"),
            Unit::Count => format!("{value:.0}"),
        }
    }
}

fn bytes(value: f64) -> String {
    let mut value = value;
    for unit in ["B", "KB", "MB", "GB"] {
        if value < 1024.0 {
            return if unit == "B" { format!("{value:.0} B") } else { format!("{value:.1} {unit}") };
        }
        value /= 1024.0;
    }
    format!("{value:.1} TB")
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
    pub rows: Vec<serde_json::Value>,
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

    fn lose(&mut self, reason: &str) {
        self.state = if self.at == 0 { State::Unavailable } else { State::Stale };
        self.reason = Some(reason.to_string());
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

/// What a page may chart, and how it is asked for again.
pub struct Chart {
    pub metric: Metric,
    /// How far back it goes, in milliseconds, and in how many steps.
    pub span_ms: i64,
    pub points: u32,
}

/// Seconds between asking for a chart again.
const CHART_EVERY: f64 = 60.0;

/// The latest reading of every metric being watched. The default is not connected, so a test
/// that builds an `AppState` never starts or reaches atmosd.
#[derive(Default)]
pub struct Feed {
    readings: BTreeMap<Metric, Reading>,
    /// The open chart, or why there is none.
    chart: Option<(Metric, Result<History, String>)>,
    /// When to ask for the chart again, on Rune's clock.
    chart_due: f64,
    link: Option<Link>,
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
        let place = Place {
            socket: paths::socket(),
            atmosd: crate::backend::atmosd_bin(),
            state: paths::state(),
            unit: true,
        };
        self.connect_to(place, waker);
    }

    /// `connect` with a place of its own, for tests.
    pub fn connect_to(&mut self, place: Place, waker: Waker) {
        self.link = Some(Link::start(place, waker));
    }

    /// Keeps the chart of an open page current, or drops it when the page has none.
    pub fn follow_chart(&mut self, chart: Option<&'static Chart>, clock: f64) {
        let open = self.chart.as_ref().map(|(metric, _)| *metric);
        let wanted = chart.map(|c| c.metric);
        if open != wanted && open.is_some() {
            self.chart = None;
        }
        if chart.is_none() {
            self.chart_due = 0.0;
            return;
        }
        if clock >= self.chart_due
            && let Some(link) = &self.link
        {
            self.chart_due = clock + CHART_EVERY;
            link.chart(chart);
        }
    }

    /// The history of the open chart. None while it is on its way.
    pub fn history(&self, metric: Metric) -> Option<Result<&History, &str>> {
        let (of, found) = self.chart.as_ref()?;
        (*of == metric).then(|| found.as_ref().map_err(String::as_str))
    }

    /// Pauses or resumes collecting in the background. `Metric::HistoryCollecting` says when it
    /// has happened.
    pub fn collect(&self, on: bool) {
        if let Some(link) = &self.link {
            link.collect(on);
        }
    }

    /// Watches exactly these. A metric that wasn't watched starts as pending.
    pub fn watch(&mut self, metrics: &[Metric]) {
        if self.readings.len() == metrics.len() && metrics.iter().all(|m| self.readings.contains_key(m)) {
            return;
        }
        self.readings.retain(|m, _| metrics.contains(m));
        for &metric in metrics {
            self.readings.entry(metric).or_default();
        }
        if let Some(link) = &self.link {
            link.want(metrics);
        }
    }

    /// Takes in what has arrived. True when a reading changed.
    pub fn receive(&mut self) -> bool {
        let news = self.link.as_ref().map(Link::take).unwrap_or_default();
        let mut changed = false;
        for item in news {
            match item {
                // A reading can still arrive just after its hub closed.
                News::Reading(metric, reading) if self.readings.contains_key(&metric) => {
                    changed |= self.readings.insert(metric, reading.clone()) != Some(reading);
                }
                News::Reading(..) => {}
                News::History(metric, history) => {
                    self.chart = Some((metric, history));
                    changed = true;
                }
                News::Lost(reason) => {
                    changed |= !self.readings.is_empty();
                    self.readings.values_mut().for_each(|r| r.lose(&reason));
                }
            }
        }
        changed
    }

    /// The latest reading, pending when the metric isn't watched.
    pub fn get(&self, metric: Metric) -> &Reading {
        static PENDING: Reading =
            Reading { state: State::Pending, reason: None, at: 0, values: BTreeMap::new(), rows: Vec::new() };
        self.readings.get(&metric).unwrap_or(&PENDING)
    }

    /// The rows of a table, in atmosd's order. Whether they are current is in [`Feed::get`].
    pub fn table<R: Row>(&self) -> Vec<R> {
        self.get(R::METRIC).rows.iter().filter_map(|row| R::deserialize(row).ok()).collect()
    }

    /// Puts a reading in place, for tests and snapshots.
    pub fn put(&mut self, metric: Metric, reading: Reading) {
        self.readings.insert(metric, reading);
    }

    /// Puts a history in place, for tests and snapshots.
    pub fn put_history(&mut self, metric: Metric, history: Result<History, String>) {
        self.chart = Some((metric, history));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_written_one_way() {
        for (unit, value, want) in [
            (Unit::Percent, 12.4, "12%"),
            (Unit::Bytes, 512.0, "512 B"),
            (Unit::Bytes, 106_744_881_152.0, "99.4 GB"),
            (Unit::BytesPerSecond, 1536.0, "1.5 KB/s"),
            (Unit::Hertz, 5_100_000_000.0, "5.10 GHz"),
            (Unit::Celsius, 41.6, "42 °C"),
        ] {
            assert_eq!(unit.format(value), want);
        }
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
        let rows = r#"{"state":"ok","at":1,"rows":[{"address":"1","name":"Headset","connected":true,"battery":80},
            {"address":"2","name":"Mouse","connected":false}]}"#;
        feed.put(Metric::BluetoothDevices, read(rows));
        let rows = feed.table::<BluetoothDevicesRow>();
        assert_eq!((rows[0].battery, rows[1].battery, rows[1].name.as_str()), (Some(80.0), None, "Mouse"));
    }

    #[test]
    fn losing_atmosd_keeps_old_values_but_says_so() {
        let mut had = Reading { state: State::Ok, at: 1, values: [(String::new(), Value::Number(4.0))].into(), ..Reading::default() };
        let mut never = Reading::default();
        // A table with no rows was read all the same.
        let mut empty = Reading { state: State::Ok, at: 1, ..Reading::default() };
        empty.lose("gone");
        assert_eq!(empty.state, State::Stale);
        had.lose("gone");
        never.lose("gone");
        assert_eq!((had.state, had.number()), (State::Stale, Some(4.0)));
        assert_eq!((never.state, never.value()), (State::Unavailable, None));
    }
}

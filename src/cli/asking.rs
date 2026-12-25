//! Asking a running atmosd, for commands that need no window.

use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::metrics::{Metric, Reading, State, Value, wire};
use crate::paths;

/// A short conversation with a running atmosd.
pub struct Atmosd {
    stream: BufReader<UnixStream>,
    /// What it said as the connection opened: its `version` and `catalogue`.
    pub hello: Json,
}

impl Atmosd {
    /// None when none is running.
    pub fn connect() -> Option<Atmosd> {
        let stream = UnixStream::connect(paths::socket()?).ok()?;
        // It gives a metric five seconds for a first reading.
        stream.set_read_timeout(Some(Duration::from_secs(8))).ok()?;
        let mut atmosd = Atmosd { stream: BufReader::new(stream), hello: Json::Null };
        atmosd.hello = atmosd.next().ok()?["result"].take();
        Some(atmosd)
    }

    pub fn running() -> Result<Atmosd, String> {
        Atmosd::connect().ok_or_else(|| "atmosd is not running. Open Atmos, or run `atmos service start`".into())
    }

    /// Waits for as long as somebody needs to type a password.
    pub fn patient(&mut self) {
        let _ = self.stream.get_ref().set_read_timeout(Some(Duration::from_secs(300)));
    }

    pub(super) fn next(&mut self) -> Result<Json, String> {
        wire::read(&mut self.stream).map_err(|e| match e.kind() {
            ErrorKind::UnexpectedEof => "atmosd closed the connection".into(),
            ErrorKind::InvalidData => format!("atmosd sent something unreadable: {e}"),
            _ => format!("atmosd did not answer: {e}"),
        })
    }

    pub fn ask(&mut self, mut request: Json) -> Result<Json, String> {
        request["id"] = json!(1);
        wire::write(self.stream.get_mut(), &request).map_err(|e| e.to_string())?;
        loop {
            let mut answer = self.next()?;
            if answer["id"] != 1 {
                continue; // it also says that it is alive
            }
            if answer["ok"] == true {
                return Ok(answer["result"].take());
            }
            return Err(answer["error"]["message"].as_str().unwrap_or("atmosd refused").to_string());
        }
    }

    pub fn readings(&mut self, names: &[&str]) -> Result<Vec<(String, Reading)>, String> {
        let mut result = self.ask(json!({"op": "metrics.get", "names": names}))?;
        let Json::Array(readings) = result["readings"].take() else {
            return Err("atmosd sent no readings".into());
        };
        let named = |r: Json| Ok((r["name"].as_str().unwrap_or_default().to_string(), serde_json::from_value(r)?));
        readings.into_iter().map(named).collect::<Result<_, serde_json::Error>>().map_err(|e| e.to_string())
    }
}

pub(super) fn get(names: &[&str]) -> Result<(), String> {
    let all: Vec<_> = Metric::ALL.iter().map(|m| m.name()).collect();
    for (name, reading) in Atmosd::running()?.readings(if names.is_empty() { &all } else { names })? {
        for line in lines(&name, &reading) {
            say!("{line}");
        }
    }
    Ok(())
}

/// One line per value: the metric, its item if it has several, and the value.
pub(super) fn lines(name: &str, reading: &Reading) -> Vec<String> {
    if reading.state != State::Ok {
        let state = format!("{:?}", reading.state).to_lowercase();
        return vec![format!("{name}\t{state}: {}", reading.reason.as_deref().unwrap_or("no reason given"))];
    }
    if reading.values.is_empty() {
        let rows = reading.rows.iter().map(|row| format!("{name}\t{row}"));
        return if reading.rows.is_empty() { vec![format!("{name}\tnone")] } else { rows.collect() };
    }
    let show = |value: &Value| Metric::from_name(name).map_or_else(|| format!("{value:?}"), |m| m.format(value));
    let mut values: Vec<_> = reading.values.iter().collect();
    // As text, 10 sorts before 2.
    values.sort_by_key(|(key, _)| (key.parse::<u32>().unwrap_or(u32::MAX), key.as_str()));
    let line = |(key, value): (&String, &Value)| match key.as_str() {
        "" => format!("{name}\t{}", show(value)),
        key => format!("{name}\t{key}\t{}", show(value)),
    };
    values.into_iter().map(line).collect()
}

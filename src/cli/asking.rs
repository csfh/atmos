//! Asking a running atmosd, for commands that need no window.

use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::metrics::{Done, Metric, Reading, Row, State, Value, wire};
use crate::paths;

/// How long an answer may take. It gives a metric five seconds for a first reading.
const PATIENCE: Duration = Duration::from_secs(8);

/// A short conversation with a running atmosd.
pub struct Atmosd {
    stream: BufReader<UnixStream>,
    /// What it said as the connection opened: its `version` and `catalogue`.
    pub hello: Json,
}

impl Atmosd {
    /// None when none is running.
    pub fn connect() -> Option<Atmosd> {
        Atmosd::at(&paths::socket()?, PATIENCE)
    }

    /// The one at this socket, if it says something within this long.
    pub fn at(socket: &Path, patience: Duration) -> Option<Atmosd> {
        let stream = UnixStream::connect(socket).ok()?;
        stream.set_read_timeout(Some(patience)).ok()?;
        let mut atmosd = Atmosd { stream: BufReader::new(stream), hello: Json::Null };
        atmosd.hello = atmosd.hear().ok()?["result"].take();
        atmosd.stream.get_ref().set_read_timeout(Some(PATIENCE)).ok()?;
        Some(atmosd)
    }

    pub fn running() -> Result<Atmosd, String> {
        Atmosd::connect().ok_or_else(|| "atmosd is not running. Open Atmos, or run `atmos service start`".into())
    }

    pub fn hear(&mut self) -> Result<Json, String> {
        wire::read(&mut self.stream).map_err(|e| match e.kind() {
            ErrorKind::UnexpectedEof => "atmosd closed the connection".into(),
            ErrorKind::InvalidData => format!("atmosd sent something unreadable: {e}"),
            _ => format!("atmosd did not answer: {e}"),
        })
    }

    /// Its other end, for whoever answers to what it says.
    pub fn answers(&self) -> std::io::Result<UnixStream> {
        self.stream.get_ref().try_clone()
    }

    pub fn ask(&mut self, mut request: Json) -> Result<Json, String> {
        request["id"] = json!(1);
        wire::write(self.stream.get_mut(), &request).map_err(|e| e.to_string())?;
        loop {
            let mut answer = self.hear()?;
            if answer["id"] != 1 {
                continue; // it also says that it is alive
            }
            if answer["ok"] == true {
                return Ok(answer["result"].take());
            }
            return Err(answer["error"]["message"].as_str().unwrap_or("atmosd refused").to_string());
        }
    }

    /// Asks for a change, and waits for as long as somebody needs to type a password.
    pub fn change(&mut self, request: Json) -> Result<Done, String> {
        let _ = self.stream.get_ref().set_read_timeout(Some(Duration::from_secs(600)));
        serde_json::from_value(self.ask(request)?).map_err(|e| e.to_string())
    }

    /// What atmosd says that one of the `metrics` or `actions` is.
    pub(super) fn described(&mut self, of: &str, name: &str) -> Result<Json, String> {
        let mut all = self.ask(json!({"op": "metrics.list"}))?;
        let found = all[of].as_array_mut().and_then(|all| all.iter_mut().find(|one| one["name"] == name));
        let kind = if of == "actions" { "action" } else { "setting" };
        found.map(Json::take).ok_or_else(|| format!("there is no {kind} called {name}. See `atmos list`"))
    }

    /// What a menu offers now.
    pub(super) fn offered(&mut self, name: &str) -> Result<Vec<String>, String> {
        let all = self.readings(&[name])?.into_iter().flat_map(|(_, reading)| reading.options);
        Ok(all.map(|option| option.value).collect())
    }

    /// The rows of a table, or why there are none.
    pub(super) fn table<R: Row>(&mut self, metric: Metric) -> Result<Vec<R>, String> {
        let Some((_, reading)) = self.readings(&[metric.name()])?.pop() else { return Ok(Vec::new()) };
        match reading.reason {
            Some(why) if reading.state != State::Ok => Err(why),
            _ => Ok(reading.rows.iter().filter_map(|row| R::deserialize(row).ok()).collect()),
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

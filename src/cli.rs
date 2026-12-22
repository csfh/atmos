//! `atmos` on the command line. Without a command it opens the window.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::metrics::{Metric, Reading, State, Value};
use crate::{Hub, install, paths, reset, service};

const HELP: &str = "\
Atmos, preferences for Omarchy

  atmos [PAGE]             open the window, on a page such as monitor or sound
  atmos get [METRIC...]    print live readings, all of them without a name
  atmos install            install Atmos and its service for this user
        [--as NAME]        under another command name
  atmos uninstall          remove both again; settings and history stay
  atmos reset [--yes]      take back every setting Atmos has changed, after asking
  atmos version

atmosd, which reads the machine and records history in the background:

  atmos service [status]   whether it is installed, running and recording
  atmos service install    start it at login, and now
  atmos service uninstall  stop it and don't start it at login
  atmos service start | stop | restart
  atmos service pause      keep it running, but stop recording history
  atmos service resume     record it again
  atmos service logs       what it had to say
";

/// Runs the command in `args` and returns the exit code, or None when the window should open.
pub fn run(args: &[String]) -> Option<i32> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] => return None,
        ["help" | "--help" | "-h", ..] => {
            say!("{}", HELP.trim_end());
            Ok(())
        }
        ["version" | "--version" | "-V"] => {
            say!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["install"] => install::install("atmos"),
        ["install", "--as", name] => install::install(name),
        ["uninstall"] => install::uninstall(),
        ["reset"] => reset::run(false),
        ["reset", "--yes"] => reset::run(true),
        ["service", ref command @ ..] if let Some(done) = service::run(command) => done,
        ["get", ref names @ ..] => get(names),
        // Rune's own flags, for snapshots and the like.
        [flag, ..] if flag.starts_with('-') => return None,
        [page, ..] if Hub::from_slug(page).is_some() => return None,
        _ => {
            eprintln!("atmos: no such command or page: atmos {}\n\n{HELP}", args.join(" "));
            return Some(2);
        }
    };
    Some(match done {
        Ok(()) => 0,
        Err(reason) => {
            eprintln!("atmos: {reason}");
            1
        }
    })
}

/// A short conversation with a running atmosd.
pub struct Atmosd {
    lines: BufReader<UnixStream>,
    /// What it said as the connection opened: its `version` and `catalogue`.
    pub hello: Json,
}

impl Atmosd {
    /// None when none is running.
    pub fn connect() -> Option<Atmosd> {
        let stream = UnixStream::connect(paths::socket()?).ok()?;
        // It gives a metric five seconds for a first reading.
        stream.set_read_timeout(Some(Duration::from_secs(8))).ok()?;
        let mut atmosd = Atmosd { lines: BufReader::new(stream), hello: Json::Null };
        atmosd.hello = atmosd.line().ok()?["result"].take();
        Some(atmosd)
    }

    pub fn running() -> Result<Atmosd, String> {
        Atmosd::connect().ok_or_else(|| "atmosd is not running. Open Atmos, or run `atmos service start`".into())
    }

    fn line(&mut self) -> Result<Json, String> {
        let mut line = String::new();
        match self.lines.read_line(&mut line) {
            Ok(0) => Err("atmosd hung up".into()),
            Ok(_) => serde_json::from_str(&line).map_err(|e| format!("atmosd sent something unreadable: {e}")),
            Err(e) => Err(format!("atmosd did not answer: {e}")),
        }
    }

    pub fn ask(&mut self, mut request: Json) -> Result<Json, String> {
        request["id"] = json!(1);
        self.lines.get_mut().write_all(format!("{request}\n").as_bytes()).map_err(|e| e.to_string())?;
        loop {
            let mut answer = self.line()?;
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

fn get(names: &[&str]) -> Result<(), String> {
    let all: Vec<_> = Metric::ALL.iter().map(|m| m.name()).collect();
    for (name, reading) in Atmosd::running()?.readings(if names.is_empty() { &all } else { names })? {
        for line in lines(&name, &reading) {
            say!("{line}");
        }
    }
    Ok(())
}

/// One line per value: the metric, its item if it has several, and the value.
fn lines(name: &str, reading: &Reading) -> Vec<String> {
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

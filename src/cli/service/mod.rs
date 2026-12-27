//! `atmos service`: atmosd as a systemd user service that starts at login.
//!
//! All else goes through atmosd. This and `atmos install` don't, as they put it there, start it and stop it.

mod starting;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::cli::Atmosd;
use crate::cli::folders;
use crate::cli::install::at;
use crate::metrics::{CATALOGUE, Metric};
use crate::paths::{self, UNIT};

pub use starting::wake;

/// How long atmosd may not say that it is well until systemd starts it again. It does with every pulse.
const WATCHDOG: &str = "WatchdogSec=30";

/// How the unit file begins.
const WRITTEN: &str = "# Written by `atmos service install`.";

/// What `atmos service` does with these words. None is for those that mean nothing.
pub fn command(words: &[&str]) -> Option<fn() -> Result<(), String>> {
    Some(match words {
        ["install"] => || {
            let own = folders::atmosd().and_then(|bin| bin.canonicalize().ok());
            install(&own.ok_or("atmosd is missing. It belongs next to atmos")?)
        },
        ["uninstall"] => || {
            if !uninstall()? {
                say!("The service is not installed.");
            }
            Ok(())
        },
        ["start"] => start,
        ["stop"] => stop,
        ["restart"] => || {
            installed()?;
            end()?;
            begin()?;
            say!("atmosd is running.");
            Ok(())
        },
        [] | ["status"] => status,
        ["pause"] => || collect(false),
        ["resume"] => || collect(true),
        ["logs"] => logs,
        _ => return None,
    })
}

/// Makes `atmosd` start at login, and now.
pub fn install(atmosd: &Path) -> Result<(), String> {
    let file = folders::service().ok_or("HOME is not set")?;
    let unit = unit(atmosd)?;
    if file.exists() && installed().is_err() {
        return Err(format!("{} belongs to something else. Remove it first", file.display()));
    }
    systemctl(&["--version"])?;
    if let Some(dir) = file.parent() {
        at(dir, fs::create_dir_all(dir))?;
    }
    at(&file, fs::write(&file, unit))?;
    end()?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", UNIT])?;
    begin()?;
    say!("atmosd is running and starts at login.");
    Ok(())
}

/// Stops and removes the service. False when there was none.
pub fn uninstall() -> Result<bool, String> {
    let Some(file) = folders::service().filter(|_| installed().is_ok()) else {
        return Ok(false);
    };
    if let Err(e) = systemctl(&["disable", UNIT]) {
        eprintln!("atmos: the service was not disabled: {e}");
    }
    end()?;
    at(&file, fs::remove_file(&file))?;
    say!("Removed {}", file.display());
    let _ = systemctl(&["daemon-reload"]);
    Ok(true)
}

/// The unit of the original Atmos has the same name, so the file has to be one of these.
pub fn installed() -> Result<(), String> {
    match folders::service() {
        Some(file) if fs::read_to_string(&file).is_ok_and(|text| text.starts_with(WRITTEN)) => Ok(()),
        _ => Err("the service is not installed. Run `atmos service install`".into()),
    }
}

/// Makes sure that the service runs, without a word.
pub fn ready() -> Result<(), String> {
    installed()?;
    begin()
}

fn start() -> Result<(), String> {
    installed()?;
    if Atmosd::connect().is_some() {
        say!("atmosd is already running.");
        return Ok(());
    }
    begin()?;
    say!("atmosd is running.");
    Ok(())
}

fn stop() -> Result<(), String> {
    if Atmosd::connect().is_none() {
        say!("atmosd is not running.");
        return Ok(());
    }
    end()?;
    say!("atmosd is stopped. Opening Atmos or your next login starts it again.");
    Ok(())
}

fn collect(on: bool) -> Result<(), String> {
    let name = Metric::HistoryCollecting.name();
    Atmosd::running()?.ask(json!({"op": "metrics.set", "key": name, "value": on}))?;
    say!("{}", if on { "Recording history in the background." } else { "Paused. Open pages stay live." });
    Ok(())
}

fn status() -> Result<(), String> {
    let service = match (installed().is_ok(), systemctl(&["is-enabled", UNIT]).is_ok()) {
        (false, _) => "not installed",
        (true, true) => "installed, starts at login",
        (true, false) => "installed, does not start at login",
    };
    say!("Service   {service}");
    let Some(mut atmosd) = Atmosd::connect() else {
        say!("atmosd    not running");
        return Ok(());
    };
    say!("atmosd    running, {}", atmosd.hello["version"].as_str().unwrap_or("unknown version"));
    let recording = match atmosd.readings(&[Metric::HistoryCollecting.name()])?.pop() {
        Some((_, r)) => match r.flag() {
            Some(true) => "recording in the background".into(),
            Some(false) => "paused".into(),
            None => format!("not available: {}", r.reason.unwrap_or_default()),
        },
        None => "not reported".into(),
    };
    say!("History   {recording}");
    Ok(())
}

fn logs() -> Result<(), String> {
    let mut journal = Command::new("journalctl");
    run_visibly(journal.args(["--user", "--unit", UNIT, "--lines", "100", "--no-pager"]), "journalctl failed")
}

/// Runs a program that prints what it has to say itself. `failed` is what to add if it fails.
pub fn run_visibly(program: &mut Command, failed: &str) -> Result<(), String> {
    match program.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(failed.into()),
        Err(e) => Err(format!("{}: {e}", program.get_program().display())),
    }
}

/// Starts the service and waits until it answers.
fn begin() -> Result<(), String> {
    systemctl(&["start", UNIT])?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match Atmosd::connect() {
            Some(atmosd) if atmosd.hello["catalogue"] == CATALOGUE => return Ok(()),
            Some(_) => return Err("it is from a different build. Run `atmos install`".into()),
            None if Instant::now() > deadline => {
                return Err(format!("it did not answer. See `journalctl --user -u {UNIT}`"));
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

/// Ends whichever atmosd is running, the service or one that was started with a window, and waits until it has
/// saved its history.
pub fn end() -> Result<(), String> {
    let _ = systemctl(&["stop", UNIT]);
    if let Some(mut atmosd) = Atmosd::connect() {
        atmosd.ask(json!({"op": "daemon.stop"})).map_err(|e| format!("the running atmosd did not stop: {e}"))?;
    }
    let Some(lock) = paths::socket().and_then(|s| fs::File::open(s.with_extension("sock.lock")).ok()) else {
        return Ok(());
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while lock.try_lock().is_err() {
        if Instant::now() > deadline {
            return Err("the running atmosd did not stop".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

pub fn systemctl(args: &[&str]) -> Result<(), String> {
    let out = Command::new("systemctl").arg("--user").args(args).output().map_err(|e| format!("systemctl: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(format!("systemctl {}: {}", args.join(" "), said.lines().next().unwrap_or("failed")))
}

/// The unit file for `atmosd`.
pub fn unit(atmosd: &Path) -> Result<String, String> {
    let state = folders::state().ok_or("HOME is not set")?;
    Ok(format!(
        "{WRITTEN}
[Unit]
Description=Atmos: live readings and history of this machine

[Service]
Type=exec
ExecStart={} --state {} daemon
Restart=on-failure
RestartSec=2
{WATCHDOG}

[Install]
WantedBy=default.target
",
        quoted(atmosd)?,
        quoted(&state)?,
    ))
}

/// A path for ExecStart. The few characters that systemd and launchers each escape their own way
/// are refused rather than guessed at.
fn quoted(path: &Path) -> Result<String, String> {
    match path.to_str() {
        Some(p) if !p.contains(['"', '\\', '%', '$', '`', '\n']) => Ok(format!("\"{p}\"")),
        _ => Err(format!("{} has a character that a service file can't hold", path.display())),
    }
}

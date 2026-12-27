//! Starting and ending atmosd.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::json;

use super::systemctl::systemctl;
use super::unit::installed;
use crate::cli::Atmosd;
use crate::paths::{self, UNIT};
use atmos_metrics::CATALOGUE;

/// Makes sure that the service runs, without a word.
pub fn ready() -> Result<(), String> {
    installed()?;
    begin()
}

pub(super) fn start() -> Result<(), String> {
    installed()?;
    if Atmosd::connect().is_some() {
        say!("atmosd is already running.");
        return Ok(());
    }
    begin()?;
    say!("atmosd is running.");
    Ok(())
}

pub(super) fn stop() -> Result<(), String> {
    if Atmosd::connect().is_none() {
        say!("atmosd is not running.");
        return Ok(());
    }
    end()?;
    say!("atmosd is stopped. Opening Atmos or your next login starts it again.");
    Ok(())
}

pub(super) fn restart() -> Result<(), String> {
    installed()?;
    end()?;
    begin()?;
    say!("atmosd is running.");
    Ok(())
}

/// Starts the service and waits until it answers.
pub(super) fn begin() -> Result<(), String> {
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

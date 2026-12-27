//! The unit file of the service.

use std::fs;
use std::path::Path;

use crate::cli::folders;

/// How long atmosd may not say that it is well until systemd starts it again. It does with every pulse.
pub(super) const WATCHDOG: &str = "WatchdogSec=30";

/// How the unit file begins.
const WRITTEN: &str = "# Written by `atmos service install`.";

/// The unit of the original Atmos has the same name, so the file has to be one of these.
pub fn installed() -> Result<(), String> {
    match folders::service() {
        Some(file) if fs::read_to_string(&file).is_ok_and(|text| text.starts_with(WRITTEN)) => Ok(()),
        _ => Err("the service is not installed. Run `atmos service install`".into()),
    }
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

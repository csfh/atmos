//! How the service is.

use super::recording::recording;
use super::systemctl::systemctl;
use super::unit::installed;
use crate::cli::Atmosd;
use crate::paths::UNIT;

pub(super) fn status() -> Result<(), String> {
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
    say!("History   {}", recording(&mut atmosd)?);
    Ok(())
}

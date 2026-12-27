//! `atmos service`: atmosd as a systemd user service that starts at login.
//!
//! All else goes through atmosd. This and `atmos install` don't, as they put it there, start it and stop it.

mod installing;
mod recording;
mod running;
mod starting;
mod status;
mod systemctl;
mod unit;

use std::process::Command;

use crate::cli::folders;
use crate::cli::programs::run_visibly;
use crate::paths::UNIT;
use recording::record;
use running::{restart, start, stop};
use status::status;

pub use installing::{install, uninstall};
pub use running::{end, ready};
pub use starting::wake;
pub use systemctl::systemctl;
pub use unit::unit;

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
        ["restart"] => restart,
        [] | ["status"] => status,
        ["pause"] => || record(false),
        ["resume"] => || record(true),
        ["logs"] => logs,
        _ => return None,
    })
}

fn logs() -> Result<(), String> {
    let mut journal = Command::new("journalctl");
    run_visibly(journal.args(["--user", "--unit", UNIT, "--lines", "100", "--no-pager"]), "journalctl failed")
}

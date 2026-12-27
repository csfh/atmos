//! `atmos mcp`: the server for coding agents, which atmosd's program has.

use std::os::unix::process::CommandExt;
use std::process::Command;

use super::{Atmosd, folders, service};

/// Becomes that server. Its output belongs to the agent, so nothing else is said there.
pub(super) fn mcp() -> Result<(), String> {
    if Atmosd::connect().is_none() {
        service::ready()?;
    }
    let atmosd = folders::atmosd().ok_or("atmosd is missing. It belongs next to atmos")?;
    Err(format!("{}: {}", atmosd.display(), Command::new(&atmosd).arg("mcp").exec()))
}

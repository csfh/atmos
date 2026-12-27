//! Asking systemd about the units of this user.

use std::process::Command;

pub fn systemctl(args: &[&str]) -> Result<(), String> {
    let out = Command::new("systemctl").arg("--user").args(args).output().map_err(|e| format!("systemctl: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(format!("systemctl {}: {}", args.join(" "), said.lines().next().unwrap_or("failed")))
}

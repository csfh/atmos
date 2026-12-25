//! Starting atmosd, and showing its log.

use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::cli::service;
use crate::paths::UNIT;

/// How atmosd can be started, best first. Under systemd it lives outside the app's control group,
/// which is emptied when the app ends, and comes back after a crash. The child is then a command
/// that ends at once.
pub(super) enum Way {
    /// The login service, if it is installed.
    Service,
    /// A unit for this session.
    Unit,
    Direct,
}

/// Opens the log of atmosd in a terminal of Omarchy's, which stays when this window closes.
pub fn show_log() -> std::io::Result<()> {
    let mut terminal = Command::new("omarchy-launch-floating-terminal-with-presentation");
    terminal.arg(format!("journalctl --user --pager-end --unit {UNIT}")).process_group(0);
    let mut child = quiet(&mut terminal).spawn()?;
    // Collects its exit status, so it doesn't stay behind as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub(super) fn start(atmosd: &Path, socket: &Path, state: Option<&Path>, way: &Way) -> std::io::Result<Child> {
    let atmosd = atmosd.canonicalize()?;
    let mut command = match way {
        Way::Service => {
            if service::installed().is_err() {
                return Err(ErrorKind::NotFound.into());
            }
            let mut systemctl = Command::new("systemctl");
            systemctl.args(["--user", "start", UNIT]);
            return quiet(&mut systemctl).spawn();
        }
        Way::Unit => {
            let mut run = Command::new("systemd-run");
            run.args(["--user", "--quiet", "--collect", "--service-type=exec", "--property=Restart=on-failure"])
                .args(["--setenv=PATH", "--unit", UNIT, "--"])
                .arg(atmosd);
            run
        }
        Way::Direct => Command::new(atmosd),
    };
    if let Some(state) = state {
        command.arg("--state").arg(state);
    }
    command.arg("--socket").arg(socket).arg("daemon").current_dir("/");
    // Ctrl-C in this window's terminal must not take it from the other windows.
    quiet(&mut command).process_group(0).spawn()
}

pub(super) fn quiet(command: &mut Command) -> &mut Command {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

//! Starting atmosd for a window that is about to open. `atmos` does so before there is one, which only connects.

use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::unit::{WATCHDOG, installed};
use crate::cli::folders;
use crate::paths::{self, UNIT};

/// How long a started atmosd has to open its socket, in all ways together. There is no window before.
const STARTUP: Duration = Duration::from_secs(2);

/// How atmosd can be started, best first. Under systemd it lives outside the control group of the window, which is
/// emptied when that ends, and comes back after a crash. The child is then a command that ends at once.
enum Way {
    /// The login service, if it is installed.
    Service,
    /// A unit for this session.
    Unit,
    Direct,
}

/// Makes sure that there is an atmosd, also where it isn't installed.
pub fn wake() -> Result<(), String> {
    let socket = paths::socket().ok_or("XDG_RUNTIME_DIR is not set")?;
    if UnixStream::connect(&socket).is_ok() {
        return Ok(());
    }
    let atmosd = folders::atmosd().and_then(|file| file.canonicalize().ok());
    let atmosd = atmosd.ok_or("atmosd is missing. Reinstall Atmos, or run `just build` in its source")?;
    start(&[Way::Service, Way::Unit, Way::Direct], &atmosd, &socket, folders::state().as_deref())
}

/// Starts it in the first of these ways that works.
fn start(ways: &[Way], atmosd: &Path, socket: &Path, state: Option<&Path>) -> Result<(), String> {
    let deadline = Instant::now() + STARTUP;
    let mut failed = String::new();
    for way in ways {
        match way.run(atmosd, socket, state).and_then(|child| wait(child, socket, deadline)) {
            Ok(()) => return Ok(()),
            Err(why) => failed = why,
        }
        if Instant::now() > deadline {
            break;
        }
    }
    Err(format!("atmosd did not start: {failed}"))
}

/// Waits until an atmosd answers. That may be another than this child, which then ends well.
fn wait(mut child: Child, socket: &Path, deadline: Instant) -> Result<(), String> {
    while UnixStream::connect(socket).is_err() {
        if child.try_wait().is_ok_and(|ended| ended.is_some_and(|status| !status.success())) {
            return Err("it stopped at once".into());
        }
        if Instant::now() > deadline {
            return Err("it did not answer".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // Collects its exit status, so it doesn't stay behind as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

impl Way {
    fn run(&self, atmosd: &Path, socket: &Path, state: Option<&Path>) -> Result<Child, String> {
        let mut command = match self {
            Way::Service => {
                installed()?;
                let mut systemctl = Command::new("systemctl");
                systemctl.args(["--user", "start", UNIT]);
                return spawn(&mut systemctl);
            }
            Way::Unit => {
                let mut run = Command::new("systemd-run");
                run.args(["--user", "--quiet", "--collect", "--service-type=exec", "--property=Restart=on-failure"])
                    .arg(format!("--property={WATCHDOG}"))
                    .args(["--setenv=PATH", "--unit", UNIT, "--"])
                    .arg(atmosd);
                run
            }
            Way::Direct => Command::new(atmosd),
        };
        if let Some(state) = state {
            command.arg("--state").arg(state);
        }
        spawn(command.arg("--socket").arg(socket).arg("daemon").current_dir("/"))
    }
}

/// Ctrl-C in the terminal of this window must not take it from the others.
fn spawn(command: &mut Command) -> Result<Child, String> {
    let quiet = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    quiet.spawn().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_can_not_start_is_explained() {
        let nowhere = Path::new("/nonexistent/atmosd.sock");
        for (program, why) in [("/usr/bin/false", "stopped at once"), ("/nonexistent/atmosd", "No such file")] {
            let told = start(&[Way::Direct], Path::new(program), nowhere, None).unwrap_err();
            assert!(told.contains(why), "{told}");
        }
    }
}

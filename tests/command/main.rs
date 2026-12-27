//! `atmos` on the command line, run as a program in a home directory of its own. A stand-in for
//! systemctl keeps the tests away from the real session.

mod changes;
mod install;
mod ways;

use atmos::Hub;
use std::fs;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Notes what it was asked and does the little that counts: `start` runs the unit's program.
const SYSTEMCTL: &str = r#"#!/bin/sh
shift
echo "$*" >> "$HOME/systemctl"
unit="$XDG_CONFIG_HOME/systemd/user/atmosd.service"
case "$1" in
start) eval "$(sed -n 's/^ExecStart=//p' "$unit") >/dev/null 2>&1 &" ;;
enable) touch "$HOME/enabled" ;;
disable) rm "$HOME/enabled" ;;
is-enabled) test -e "$HOME/enabled" ;;
esac
"#;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let home = Home(std::env::temp_dir().join(format!("atmos-install-{name}-{}", std::process::id())));
        fs::create_dir_all(home.0.join("fake")).unwrap();
        fs::create_dir_all(home.0.join("run")).unwrap();
        // Nothing here may ask for a password, or close a window of whoever runs the tests.
        for (name, script) in [("systemctl", SYSTEMCTL), ("pkexec", "#!/bin/sh\n"), ("quickshell", "#!/bin/sh\n")] {
            // Written by another process. What a test beside this one starts would hold a file open that is written
            // here, and then it can't be run.
            let (text, program) = (home.0.join("fake/script"), home.0.join("fake").join(name));
            fs::write(&text, script).unwrap();
            let made = Command::new("install").args(["-m", "755"]).args([&text, &program]).status().unwrap();
            assert!(made.success(), "{name}");
        }
        home
    }

    fn command(&self, program: &Path, args: &[&str]) -> Command {
        let path = format!("{}:{}", self.0.join("fake").display(), std::env::var("PATH").unwrap());
        let mut command = Command::new(program);
        command
            .args(args)
            .env("PATH", path)
            .env("HOME", &self.0)
            .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
            // Nothing here may open a window on the desktop of whoever runs the tests.
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY")
            .env("XDG_RUNTIME_DIR", self.0.join("run"))
            .env("XDG_CONFIG_HOME", self.0.join(".config"))
            .env("XDG_DATA_HOME", self.0.join(".local/share"))
            .env("XDG_STATE_HOME", self.0.join(".local/state"))
            .env("XDG_CACHE_HOME", self.0.join(".cache"));
        command
    }

    fn run(&self, program: &Path, args: &[&str]) -> Output {
        self.command(program, args).output().unwrap()
    }

    /// What `atmos ARGS` prints. It must succeed.
    fn atmos(&self, args: &[&str]) -> String {
        let out = self.run(Path::new(env!("CARGO_BIN_EXE_atmos")), args);
        assert!(out.status.success(), "atmos {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn refused(&self, args: &[&str]) -> String {
        let out = self.run(Path::new(env!("CARGO_BIN_EXE_atmos")), args);
        assert!(!out.status.success(), "atmos {args:?}: {out:?}");
        String::from_utf8(out.stderr).unwrap()
    }

    /// What `atmos LINE` prints, or why it fails.
    fn said(&self, line: &str) -> String {
        self.atmos(&line.split(' ').collect::<Vec<_>>())
    }

    fn said_no(&self, line: &str) -> String {
        self.refused(&line.split(' ').collect::<Vec<_>>())
    }

    /// Every file that isn't the test's own, a history or a runtime file.
    fn installed(&self) -> Vec<String> {
        fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
            for path in fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
                if path.is_dir() && !path.is_symlink() { walk(&path, found) } else { found.push(path) }
            }
        }
        let mut found = Vec::new();
        for dir in [".local/bin", ".local/share", ".config"] {
            walk(&self.0.join(dir), &mut found);
        }
        let mut found: Vec<_> = found.iter().map(|p| p.strip_prefix(&self.0).unwrap().display().to_string()).collect();
        found.sort();
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        // Only the atmosd of this home keeps its history there.
        let own = format!("--state {}/", self.0.display());
        let _ = Command::new("pkill").args(["-KILL", "-f", "--", &own]).status();
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn package(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// What a made-up machine is made from.
fn testdata(name: &str) -> PathBuf {
    package("backend/internal/metrics/testdata").join(name)
}

/// atmosd of a made-up machine, which `atmos` in this home talks to.
struct MadeUp(std::process::Child);

impl MadeUp {
    fn start(home: &Home) -> (MadeUp, PathBuf) {
        MadeUp::start_with(home, &[])
    }

    /// One whose settings take what they are set to, where commands do nothing.
    fn obliging(home: &Home) -> (MadeUp, PathBuf) {
        MadeUp::start_with(home, &["--obliging"])
    }

    fn start_with(home: &Home, flags: &[&str]) -> (MadeUp, PathBuf) {
        let root = home.0.join("root");
        fs::create_dir(&root).unwrap();
        for part in ["before", "given"] {
            let from = testdata(part).join(".");
            assert!(Command::new("cp").arg("-a").arg(from).arg(&root).status().unwrap().success());
        }
        fs::create_dir_all(home.0.join("run/atmos")).unwrap();
        let socket = home.0.join("run/atmos/atmosd.sock");
        let mut atmosd = Command::new(package("bin/atmosd"));
        atmosd.args(flags).arg("--root").arg(&root).arg("--socket").arg(&socket);
        let running = atmosd.arg("--state").arg(home.0.join(".local/state/atmos")).arg("daemon").spawn().unwrap();
        while UnixStream::connect(&socket).is_err() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        (MadeUp(running), root)
    }
}

impl Drop for MadeUp {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn mistakes_are_told_and_help_is_there() {
    let home = Home::new("help");
    assert!(home.refused(&["instal"]).contains("no such command or page: atmos instal"));
    assert!(home.refused(&["service", "begin"]).contains("no such command or page: atmos service begin"));
    // As over SSH.
    for args in [&[][..], &["sound"], &["search", "wifi"]] {
        let said = home.refused(args);
        assert!(said.starts_with("atmos: the window can't be opened, as this terminal has no desktop"), "{said}");
        assert!(said.contains("`atmos get`") && !said.contains("panicked"), "{said}");
    }
    let help = home.atmos(&["help"]);
    assert!(help.contains("atmos uninstall"));
    let unnamed: Vec<_> = Hub::ALL.iter().filter(|hub| !help.contains(hub.slug())).collect();
    assert!(unnamed.is_empty(), "{unnamed:?}");
    assert_eq!(home.atmos(&["version"]).trim(), env!("CARGO_PKG_VERSION"));
}

/// Who guesses the name of a page or a command is told what it is called, in a line or a few, and not all there
/// is. Nothing is done on a guess.
#[test]
fn a_guess_leads_to_the_name() {
    let home = Home::new("guess");
    let told = |said: &str| -> Vec<String> {
        let lines = said.lines().filter_map(|line| line.strip_prefix("  atmos "));
        lines.map(|line| line.split_whitespace().next().unwrap_or_default().to_string()).collect()
    };
    for (guess, names) in [
        (&["wifi"][..], &["network"][..]),
        (&["Wi-Fi"], &["network"]),
        (&["storage"], &["disks"]),
        (&["night", "light"], &["displays"]),
        (&["dispalys"], &["displays"]),
        (&["instal"], &["install"]),
        (&["reset", "now"], &["reset"]),
        (&["upgrade"], &["update", "software", "system"]),
        (&["service", "begin"], &["service"; 7]),
        (&["zzz"], &[]),
    ] {
        let said = home.refused(guess);
        assert_eq!(told(&said), names, "{guess:?}: {said}");
        assert_eq!(said.contains("Did you mean:"), !names.is_empty(), "{guess:?}");
        assert!(said.trim_end().ends_with("All commands and pages: atmos help"), "{guess:?}");
    }
    assert!(home.installed().is_empty());
}

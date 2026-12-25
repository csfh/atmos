//! `atmos` on the command line, run as a program in a home directory of its own. A stand-in for
//! systemctl keeps the tests away from the real session.

use atmos::Hub;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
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
            let program = home.0.join("fake").join(name);
            fs::write(&program, script).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        home
    }

    fn run(&self, program: &Path, args: &[&str]) -> Output {
        let path = format!("{}:{}", self.0.join("fake").display(), std::env::var("PATH").unwrap());
        Command::new(program)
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
            .env("XDG_CACHE_HOME", self.0.join(".cache"))
            .output()
            .unwrap()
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

fn expected(name: &str) -> Vec<String> {
    let mut all = vec![
        ".config/systemd/user/atmosd.service".to_string(),
        format!(".local/bin/{name}"),
        format!(".local/share/applications/{name}.desktop"),
        ".local/share/atmos/bin/atmos".to_string(),
        ".local/share/atmos/bin/atmosd".to_string(),
    ];
    all.sort();
    all
}

#[test]
fn install_use_and_uninstall() {
    let home = Home::new("life");
    assert!(home.atmos(&["service"]).contains("not installed"));
    assert!(home.refused(&["service", "pause"]).contains("not running"));
    assert!(home.refused(&["service", "start"]).contains("atmos service install"));

    let said = home.atmos(&["install"]);
    assert!(said.contains("starts at login") && said.contains("not on your PATH"), "{said}");
    assert_eq!(home.installed(), expected("atmos"));
    let status = home.atmos(&["service", "status"]);
    for want in ["installed, starts at login", "atmosd    running", "recording in the background"] {
        assert!(status.contains(want), "{status}");
    }
    home.atmos(&["service", "pause"]);
    assert!(home.atmos(&["service", "restart"]).contains("is running"));
    assert!(home.atmos(&["service"]).contains("paused"), "a restart forgot the pause");
    home.atmos(&["service", "resume"]);
    assert!(home.atmos(&["service", "stop"]).contains("is stopped"));
    assert!(home.atmos(&["service"]).contains("not running"));
    assert!(home.atmos(&["service", "stop"]).contains("is not running"));
    home.atmos(&["service", "start"]);
    assert!(home.atmos(&["service", "start"]).contains("already running"));
    let model = home.atmos(&["get", "hardware.model", "history.collecting"]);
    assert!(model.contains("hardware.model\t") && model.contains("history.collecting\tOn"), "{model}");
    assert!(home.refused(&["get", "no.such"]).contains("no.such"));

    // Again, from the installed copy: a repair. Then under another name, which takes the first away.
    let installed = home.0.join(".local/bin/atmos");
    fs::remove_file(home.0.join(".local/share/applications/atmos.desktop")).unwrap();
    assert!(home.run(&installed, &["install"]).status.success());
    assert_eq!(home.installed(), expected("atmos"));
    home.atmos(&["install", "--as", "atmos-next"]);
    assert_eq!(home.installed(), expected("atmos-next"));

    let said = home.atmos(&["uninstall"]);
    assert!(said.contains("are kept"), "{said}");
    assert_eq!(home.installed(), Vec::<String>::new());
    assert!(home.0.join(".local/state/atmos/history.db").is_file(), "the history was removed");
    assert!(!home.0.join("enabled").exists() && home.atmos(&["service"]).contains("not running"));
    assert!(home.atmos(&["uninstall"]).contains("not installed"));
}

/// A gap set in an older Atmos won over Omarchy's shortcut that removes the gaps.
#[test]
fn an_install_mends_what_an_older_one_wrote() {
    let home = Home::new("mend");
    let file = home.0.join(".config/hypr/atmos.lua");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let old = "-- Mine\nhl.config({ general = { gaps_in = 4 } }) -- atmos:general.gaps_in\n";
    fs::write(&file, old).unwrap();
    assert!(home.atmos(&["install"]).contains("Updated ~/.config/hypr/atmos.lua"));
    let now = fs::read_to_string(&file).unwrap();
    let added = now.strip_prefix(old).unwrap_or_else(|| panic!("{now}"));
    assert!(added.lines().count() == 1 && added.contains("window-no-gaps.lua"), "{now}");
    assert!(!home.atmos(&["install"]).contains("Updated"), "again");
    assert_eq!(fs::read_to_string(&file).unwrap(), now);
}

/// The service alone, for an Atmos that something else installed.
#[test]
fn the_service_can_be_installed_alone() {
    let home = Home::new("alone");
    home.atmos(&["service", "install"]);
    let unit = ".config/systemd/user/atmosd.service";
    assert_eq!(home.installed(), [unit]);
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("bin/atmosd");
    let text = fs::read_to_string(home.0.join(unit)).unwrap();
    assert!(text.contains(&format!("ExecStart=\"{}\"", program.display())), "{text}");
    assert!(home.atmos(&["service"]).contains("atmosd    running"));
    home.atmos(&["service", "uninstall"]);
    assert_eq!(home.installed(), Vec::<String>::new());
    assert!(home.atmos(&["service"]).contains("not running"));
    assert!(home.atmos(&["service", "uninstall"]).contains("not installed"));
}

/// `uninstall` with nothing installed leaves an atmosd from a source folder running.
#[test]
fn uninstalling_nothing_stops_nothing() {
    let home = Home::new("none");
    home.atmos(&["service", "install"]);
    fs::remove_file(home.0.join(".config/systemd/user/atmosd.service")).unwrap();
    assert!(home.atmos(&["uninstall"]).contains("not installed"));
    assert!(home.atmos(&["service", "uninstall"]).contains("not installed"));
    assert!(home.atmos(&["service"]).contains("atmosd    running"));
}

#[test]
fn what_belongs_to_something_else_is_left_alone() {
    let home = Home::new("other");
    let (bin, apps) = (home.0.join(".local/bin"), home.0.join(".local/share/applications"));
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&apps).unwrap();
    symlink("/opt/other/atmos", bin.join("atmos")).unwrap();
    let before = home.installed();
    let said = home.refused(&["install"]);
    assert!(said.contains(".local/bin/atmos belongs to something else") && said.contains("--as NAME"), "{said}");
    fs::write(apps.join("taken.desktop"), "[Desktop Entry]\nName=Taken\n").unwrap();
    assert!(home.refused(&["install", "--as", "taken"]).contains("taken.desktop"));
    fs::remove_file(apps.join("taken.desktop")).unwrap();
    assert!(home.refused(&["install", "--as", "../x"]).contains("can't be a command name"));
    assert_eq!(home.installed(), before, "a refused install changed something");
    assert!(!home.0.join("systemctl").exists(), "a refused install reached systemd");

    home.atmos(&["install", "--as", "atmos-next"]);
    home.atmos(&["uninstall"]);
    assert_eq!(home.installed(), before);
}

/// The original Atmos as its own installer leaves it, with a setting in the user's files and a file of theirs.
fn original(home: &Home) {
    let put = |path: &str, text: &str| {
        let path = home.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let app = home.0.join(".local/share/atmos");
    for part in ["bin/atmos", "bin/ratmos", "pages/Home.qml", "services/Hubs.js", "shell.qml", "REVISION", "mine.txt"] {
        put(&format!(".local/share/atmos/{part}"), part);
    }
    for unit in ["ratmos.socket", "ratmos.service", "ratmos-sampler.service"] {
        put(&format!(".config/systemd/user/{unit}"), unit);
    }
    put(".local/share/applications/atmos.desktop", &format!("TryExec={}\n", app.join("bin/atmos").display()));
    put(".config/hypr/looknfeel.lua", "-- atmos:look begin\nhl.config({})\n-- atmos:look end\n");
    put(".config/hypr/atmos.lua", "o.window(\"dev.csfh.atmos\", { tile = true })\n");
    put(".config/atmos/channel", "stable\n");
    put(".cache/atmos/src/shell.qml", "");
    put(".cache/atmos/src/.git/HEAD", "");
    put(".cache/atmos/previews/one.png", "");
    fs::create_dir_all(home.0.join(".local/bin")).unwrap();
    symlink(app.join("bin/atmos"), home.0.join(".local/bin/atmos")).unwrap();
}

/// The original has the same names for everything. This one takes its place, and its settings stay.
#[test]
fn the_original_is_replaced() {
    let home = Home::new("original");
    original(&home);
    let before = home.installed();
    for command in ["uninstall", "update"] {
        assert!(home.refused(&[command]).contains("the original Atmos is installed"), "{command}");
    }
    assert_eq!(home.installed(), before);

    assert!(home.atmos(&["install"]).contains("taken the place of the original Atmos"));
    let kept = [".config/hypr/atmos.lua", ".config/hypr/looknfeel.lua", ".local/share/atmos/mine.txt"];
    let mut all: Vec<_> = expected("atmos").into_iter().chain(kept.map(String::from)).collect();
    all.sort();
    assert_eq!(home.installed(), all);
    assert!(home.atmos(&["service"]).contains("running"));
    let asked = fs::read_to_string(home.0.join("systemctl")).unwrap();
    for unit in ["ratmos-sampler.service", "ratmos.service", "ratmos.socket"] {
        assert!(asked.contains(&format!("disable --now {unit}\n")), "{asked}");
    }
    assert!(!home.0.join(".local/share/atmos.original").exists() && !home.0.join(".cache/atmos/src").exists());
    assert!(home.0.join(".cache/atmos/previews/one.png").exists());
    // From here on it is as any other.
    home.atmos(&["install"]);
    home.atmos(&["uninstall"]);
    assert_eq!(home.installed(), kept);
}

/// If this one can't be installed, the original is there again as it was.
#[test]
fn the_original_comes_back_when_the_install_fails() {
    let home = Home::new("original-back");
    original(&home);
    // A service of that name that isn't this one's is found last of all.
    let unit = home.0.join(".config/systemd/user/atmosd.service");
    fs::write(&unit, "[Unit]\nDescription=Atmos sampler\n").unwrap();
    let before = home.installed();
    let read = |path: &str| fs::read_to_string(home.0.join(path)).unwrap();
    let said = home.refused(&["install"]);
    assert!(
        said.contains("belongs to something else") && said.contains("The original Atmos is still installed"),
        "{said}"
    );
    assert!(!said.contains("Atmos is installed, but"), "{said}");
    assert_eq!(home.installed(), before);
    assert_eq!(read(".local/share/atmos/bin/atmos"), "bin/atmos");
    assert_eq!(read(".local/bin/atmos"), "bin/atmos");
    assert_eq!(read(".config/systemd/user/ratmos.service"), "ratmos.service");
    assert!(read(".local/share/applications/atmos.desktop").starts_with("TryExec="));
    assert!(read("systemctl").contains("enable --now ratmos.socket\n"));
    assert!(fs::read_to_string(&unit).unwrap().contains("sampler"));
    assert!(home.0.join(".cache/atmos/src/shell.qml").exists());
}

#[test]
fn reset_takes_back_only_what_is_atmos() {
    let home = Home::new("reset");
    let put = |path: &str, text: &str| {
        let path = home.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let read = |path: &str| fs::read_to_string(home.0.join(path)).unwrap();
    assert!(home.atmos(&["reset", "--yes"]).contains("Nothing to reset"));

    let block = |name: &str| format!("-- atmos:{name} begin\nhl.config({{}})\n-- atmos:{name} end\n");
    let main = "require(\"hypr.atmos_layout\")\nrequire(\"default.hypr.omarchy\")\nrequire(\"hypr.atmos\")\nrequire(\"mine\")\n";
    let window = "-- Tile it.\no.window(\"dev.csfh.atmos\", { tile = true })\n\n";
    put(".config/hypr/hyprland.lua", main);
    put(".config/hypr/atmos.lua", &(window.to_string() + &block("workspaces")));
    put(".config/hypr/atmos_layout.lua", "-- layout\n");
    // As a dotfile manager keeps it.
    put("dotfiles/input.lua", &format!("-- mine\n\n{}", block("input")));
    symlink(home.0.join("dotfiles/input.lua"), home.0.join(".config/hypr/input.lua")).unwrap();
    put(".config/hypr/bindings.lua", "mine()\n");
    put(".config/environment.d/10-atmos.conf", "# atmos:env begin\nA=1\n# atmos:env end\n");
    put(".config/atmos/settings.json", "{\"volume\": 1}");
    put(".config/hypr/input.lua.atmos.lock", "");
    put(".config/hypr/notes.atmos.lock", "mine");
    put(".local/state/omarchy/toggles/hypr/gaps.lua.atmos.lock", "");
    put(".local/state/atmos/history.db", "history");

    // Without a terminal it only tells.
    let before = home.installed();
    let out = home.run(Path::new(env!("CARGO_BIN_EXE_atmos")), &["reset"]);
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success() && said.contains("input.lua: remove the Atmos settings for input"), "{said}");
    assert_eq!((home.installed(), read(".config/hypr/hyprland.lua").as_str()), (before, main));

    // One file it can't make sense of stops all of it.
    put(".config/hypr/looknfeel.lua", "-- atmos:look begin\nmine()\n");
    assert!(home.refused(&["reset", "--yes"]).contains("looknfeel.lua"));
    assert_eq!(read(".config/hypr/hyprland.lua"), main);
    fs::remove_file(home.0.join(".config/hypr/looknfeel.lua")).unwrap();

    let said = home.atmos(&["reset", "--yes"]);
    let left = ["bindings.lua", "hyprland.lua", "input.lua", "notes.atmos.lock"].map(|f| format!(".config/hypr/{f}"));
    assert_eq!(home.installed(), left);
    assert_eq!(read(".config/hypr/hyprland.lua"), "require(\"default.hypr.omarchy\")\nrequire(\"mine\")\n");
    assert_eq!(read("dotfiles/input.lua"), "-- mine\n");
    assert!(home.0.join(".config/hypr/input.lua").is_symlink());
    assert!(!home.0.join(".local/state/omarchy/toggles/hypr/gaps.lua.atmos.lock").exists());
    assert_eq!(read(".local/state/atmos/history.db"), "history");
    let backup = said.lines().find_map(|line| line.strip_prefix("The files as they were are in ")).unwrap();
    let backup = Path::new(backup.trim_end_matches('.'));
    assert_eq!(fs::read_to_string(backup.join(".config/hypr/hyprland.lua")).unwrap(), main);
    assert!(fs::read_to_string(backup.join(".config/hypr/atmos.lua")).unwrap().contains("workspaces begin"));
    assert!(home.atmos(&["reset", "--yes"]).contains("Nothing to reset"));

    // What this Atmos writes.
    put(".config/hypr/hyprland.lua", "require(\"mine\")\nrequire(\"hypr.atmos\")\n");
    put(
        ".config/hypr/atmos.lua",
        "-- Settings changed in Atmos.\nhl.config({ general = { gaps_in = 5 } }) -- atmos:general.gaps_in\n",
    );
    put(".config/atmos/window.json", "{}");
    put(".config/atmos/atmosd.json", "{}");
    put(".config/atmos/profiles/evening.json", "{}");
    put(".config/autostart/mine.desktop", "[Desktop Entry]\n");
    put(".config/autostart/theirs.desktop", "[Desktop Entry]\nX-Atmos=true\nHidden=true\n");
    put(".config/systemd/user/atmos-updates.timer", "# Written by Atmos.\n[Timer]\n");
    put(".config/systemd/user/atmos-updates.service", "# Written by Atmos.\n[Service]\n");
    home.atmos(&["reset", "--yes"]);
    assert_eq!(read(".config/hypr/hyprland.lua"), "require(\"mine\")\n");
    let left: Vec<_> = home.installed().into_iter().filter(|f| !f.starts_with(".config/hypr/")).collect();
    assert_eq!(left, [".config/autostart/mine.desktop"]);
    assert!(!home.0.join(".config/atmos").exists());
    assert!(read("systemctl").contains("disable --now atmos-updates.timer"));

    // Lines the user added to atmos.lua keep it, and keep it loaded.
    put(".config/hypr/hyprland.lua", main);
    put(".config/hypr/atmos.lua", &format!("{window}mine()\n\n{}", block("windows")));
    home.atmos(&["reset", "--yes"]);
    assert_eq!(read(".config/hypr/atmos.lua"), format!("{window}mine()\n"));
    assert!(read(".config/hypr/hyprland.lua").contains("require(\"hypr.atmos\")\n"));
}

/// On a made-up machine, atmosd sets back what it changed, but not what somebody changed since.
#[test]
fn reset_sets_values_back() {
    let home = Home::new("back");
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = home.0.join("root");
    let copied =
        Command::new("cp").arg("-r").arg(package.join("backend/internal/metrics/testdata/before")).arg(&root).status();
    assert!(copied.unwrap().success());
    // It is called something else than its code.
    let sinks = root.join("commands/pactl -f json list sinks");
    let named = fs::read_to_string(&sinks).unwrap().replace("\"Headset\"", "\"USB headset\"");
    fs::write(&sinks, named).unwrap();
    fs::create_dir_all(home.0.join("run/atmos")).unwrap();
    let socket = home.0.join("run/atmos/atmosd.sock");
    let atmosd = package.join("bin/atmosd");
    let mut running = Command::new(&atmosd)
        .arg("--root")
        .arg(&root)
        .arg("--socket")
        .arg(&socket)
        .arg("--state")
        .arg(home.0.join(".local/state/atmos"))
        .arg("daemon")
        .spawn()
        .unwrap();
    while !socket.exists() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let set = |key: &str, value: &str| {
        let fields = format!(r#"{{"key": "{key}", "value": {value}}}"#);
        let socket = socket.to_str().unwrap();
        let out = home.run(&atmosd, &["--socket", socket, "ask", "metrics.set", &fields]);
        assert!(out.status.success(), "{key}: {out:?}");
    };
    // What the made-up display is after each command.
    let desktop = root.join("hyprland.json");
    let was = fs::read_to_string(&desktop).unwrap();
    let monitor = |line: &str, scale: &str, turn: &str| {
        let to = was.replace("\"scale\": 1.5667", &format!("\"scale\": {scale}"));
        let to = to.replace("\"transform\": 0", &format!("\"transform\": {turn}"));
        assert_ne!(to, was);
        let effect = root.join("effects").join(line);
        fs::create_dir_all(&effect).unwrap();
        fs::write(effect.join("hyprland.json"), to).unwrap();
    };
    monitor("omarchy-hyprland-monitor-scaling --monitor eDP-1 2", "2", "0");
    monitor("omarchy-hyprland-monitor-rotate --monitor eDP-1 90", "2", "1");
    monitor("omarchy-hyprland-monitor-rotate --monitor eDP-1 0", "2", "0");
    monitor("omarchy-hyprland-monitor-scaling --monitor eDP-1 1.57", "1.5667", "1");
    let run = |op: &str, fields: &str| {
        let out = home.run(&atmosd, &["--socket", socket.to_str().unwrap(), "ask", op, fields]);
        assert!(out.status.success(), "{fields}: {out:?}");
    };
    let shown = |key: &str| home.atmos(&["get", key]).trim().split('\t').next_back().unwrap().to_string();
    let (width, lock) = (shown("bar.width"), shown("idle.lock"));
    set("bar.width", "40");
    set("bar.width", "44");
    set("bar.height", "32");
    set("idle.lock", "900");
    set("idle.dim", "120");
    assert_ne!((shown("bar.width"), shown("idle.lock")), (width.clone(), lock.clone()));
    let bar = root.join("home/user/.config/omarchy/shell.toml");
    fs::write(&bar, fs::read_to_string(&bar).unwrap().replace("size-horizontal = 32", "size-horizontal = 46")).unwrap();

    run("actions.run", r#"{"key": "displays.set_scale", "value": {"display": "eDP-1", "scale": "2"}}"#);
    run("trials.keep", r#"{"key": "displays.set_scale eDP-1"}"#);
    run("actions.run", r#"{"key": "displays.set_rotation", "value": {"display": "eDP-1", "rotation": "90"}}"#);
    run("trials.keep", r#"{"key": "displays.set_rotation eDP-1"}"#);

    let chosen = root.join("effects/omarchy-audio-output-set-default 1 speakers/commands");
    fs::create_dir_all(&chosen).unwrap();
    fs::write(chosen.join("pactl get-default-sink"), "speakers\n").unwrap();
    set("audio.output", "\"speakers\"");
    let asked = home.run(Path::new(env!("CARGO_BIN_EXE_atmos")), &["reset"]);
    let asked = String::from_utf8_lossy(&asked.stdout).to_string();
    assert!(asked.contains("set Sound: Output device back from Built-in speakers to USB headset"), "{asked}");
    // It is unplugged.
    let mut all: Vec<serde_json::Value> = serde_json::from_str(&fs::read_to_string(&sinks).unwrap()).unwrap();
    all.retain(|sink| sink["name"] != "headset");
    fs::write(&sinks, serde_json::to_string(&all).unwrap()).unwrap();

    let said = home.atmos(&["reset", "--yes"]);
    assert!(said.contains("USB headset is not available, so Sound: Output device can't be set back to it."), "{said}");
    let turned = said.find("set the rotation of Built-in display back from 90° to 0°");
    let scaled = said.find("set the scale of Built-in display back from 2× to 1.57×");
    assert!(turned.is_some() && turned < scaled, "{said}");
    let trials = home
        .run(&atmosd, &["--socket", socket.to_str().unwrap(), "ask", "metrics.get", r#"{"names": ["atmos.trials"]}"#]);
    assert!(!String::from_utf8_lossy(&trials.stdout).contains("displays."), "it would go back: {trials:?}");
    let did = fs::read_to_string(root.join("did")).unwrap();
    assert!(
        did.contains("monitor-rotate --monitor eDP-1 0\n") && did.contains("monitor-scaling --monitor eDP-1 1.57\n"),
        "{did}"
    );
    assert!(said.contains("set Bar: Width back from 44 px to 34 px"), "{said}");
    assert_eq!((shown("bar.width"), shown("idle.lock")), (width, lock));
    assert_eq!(shown("bar.height"), "46 px");
    assert!(said.contains("set Idle: Dim the screen after back from 2 min to Never"), "{said}");
    assert!(!root.join("home/user/.config/atmos/atmosd.json").exists());
    assert!(!home.atmos(&["reset", "--yes"]).contains("  set "));

    // An agent talks to the same atmosd.
    let ask = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"read","arguments":{"names":["bar.width"]}}}"#;
    let atmos = env!("CARGO_BIN_EXE_atmos");
    let out = home.run(Path::new("sh"), &["-c", &format!("echo '{ask}' | {atmos} mcp")]);
    assert!(String::from_utf8_lossy(&out.stdout).contains(r#"\":34"#), "{out:?}");
    running.kill().unwrap();
    running.wait().unwrap();
}

/// The script that installs the first release also brings the next, under the name it has.
#[test]
fn a_release_is_installed_and_updated() {
    let home = Home::new("release");
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = home.0.join("out");
    let arch = std::env::consts::ARCH;
    // The latest, as GitHub tells it, which also has a file as the original's releases do.
    let publish = |version: &str| {
        let file = format!("atmos-{version}-linux-{arch}.tar.gz");
        let script = format!(
            r#"set -e; mkdir -p '{out}/{version}'; cd '{out}/{version}'; mkdir in; cp '{atmos}' '{atmosd}' in; tar -C in -I "gzip -1" -cf {file} atmos atmosd; sha256sum {file} > SHA256SUMS
            printf '{{"assets": [{{"browser_download_url": "file://{out}/v9/atmos-v9.tar.gz"}}, {{"browser_download_url": "file://{out}/{version}/{file}"}}]}}' > '{out}/releases'"#,
            out = out.display(),
            atmos = env!("CARGO_BIN_EXE_atmos"),
            atmosd = package.join("bin/atmosd").display(),
        );
        assert!(Command::new("sh").args(["-c", &script]).status().unwrap().success());
        out.join(version).join(file)
    };
    let releases = format!("ATMOS_RELEASES=file://{}/releases", out.display());
    let install = |extra: &str| {
        let script = package.join("install.sh");
        home.run(Path::new("env"), &[&releases, extra, "sh", script.to_str().unwrap()])
    };
    let update = || home.run(Path::new("env"), &[&releases, env!("CARGO_BIN_EXE_atmos"), "update"]);

    assert!(!update().status.success(), "it updated what isn't installed");
    publish(env!("CARGO_PKG_VERSION"));
    let said = install("ATMOS_NAME=prefs");
    assert!(said.status.success(), "{said:?}");
    assert_eq!(home.installed(), expected("prefs"));

    let said = update();
    assert!(String::from_utf8_lossy(&said.stdout).contains("is the newest"), "{said:?}");
    publish("0.0.1");
    let said = update();
    assert!(String::from_utf8_lossy(&said.stdout).contains("newer than the latest release, 0.0.1"), "{said:?}");
    let archive = publish("99.0.0");
    let said = update();
    assert!(String::from_utf8_lossy(&said.stdout).contains("Downloading Atmos 99.0.0"), "{said:?}");
    assert_eq!(home.installed(), expected("prefs"));

    fs::write(archive, "something else").unwrap();
    let said = update();
    assert!(!said.status.success() && String::from_utf8_lossy(&said.stderr).contains("is damaged"), "{said:?}");
    home.atmos(&["uninstall"]);
}

/// Whoever reads the output may stop early. The work is done all the same.
#[test]
fn output_that_nobody_reads_stops_nothing() {
    let home = Home::new("pipe");
    let atmos = env!("CARGO_BIN_EXE_atmos");
    // `true` has gone before atmos writes a word.
    let script = format!("set -o pipefail; {{ sleep 0.2; {atmos} install; }} | true");
    let out = home.run(Path::new("bash"), &["-c", &script]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(home.installed(), expected("atmos"));
    home.atmos(&["uninstall"]);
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

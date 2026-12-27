//! Installing Atmos, its service and its updates, and taking them away.

use std::os::unix::fs::symlink;

use super::*;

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
    publish("99.0.0");
    let said = update();
    assert!(String::from_utf8_lossy(&said.stdout).contains("Downloading Atmos 99.0.0"), "{said:?}");
    assert_eq!(home.installed(), expected("prefs"));

    // A candidate comes before the release that it is for.
    for (has, latest, says) in [
        ("99.0.0-rc.1", "99.0.0", "Downloading Atmos 99.0.0\n"),
        ("99.1.0-rc.2", "99.1.0-rc.10", "Downloading Atmos 99.1.0-rc.10\n"),
        ("99.2.0", "99.2.0-rc.1", "Atmos 99.2.0 is newer than the latest release, 99.2.0-rc.1."),
    ] {
        if latest != "99.0.0" {
            publish(latest);
        }
        let (has, script) = (format!("ATMOS_HAVE={has}"), package.join("install.sh"));
        let said = home.run(Path::new("env"), &[&releases, &has, "ATMOS_NAME=prefs", "sh", script.to_str().unwrap()]);
        assert!(said.status.success() && String::from_utf8_lossy(&said.stdout).contains(says), "{said:?}");
    }

    let archive = publish("99.3.0");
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

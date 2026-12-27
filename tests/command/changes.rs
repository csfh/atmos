//! Settings, actions, and undoing them, as somebody types them.

use super::*;

/// All that the window does can be done from the command line: atmosd does it for both, and remembers it for both.
#[test]
fn the_command_line_does_what_the_window_does() {
    let home = Home::new("commands");
    for command in [&["list"][..], &["set", "idle.lock", "900"], &["undo"], &["reset", "--yes"]] {
        assert!(home.refused(command).contains("atmos service start"), "{command:?}");
    }
    let _running = MadeUp::start(&home);
    let atmos = |line: &str| home.said(line);
    let refused = |line: &str| home.said_no(line);

    // What there is.
    let all = atmos("list");
    let has = |all: &str, line: &str| all.lines().any(|l| l.split_whitespace().collect::<Vec<_>>().join(" ") == line);
    for line in ["idle.stay_awake on or off", "cpu.usage", "services.stop name=TEXT user=on|off"] {
        assert!(has(&all, line), "no {line}: {all}");
    }
    assert!(!atmos("list idle").contains("services.stop"));
    // A menu of this machine is read only when it is asked about.
    assert!(has(&all, "audio.output see `atmos list audio.output`") && !atmos("list audio.output").contains("see `"));
    assert!(refused("list nothing.like").contains("nothing.like"));
    // By what it is called, as in the window.
    for (words, line) in [
        ("timer", "notifications.add_reminder time=TEXT [message=TEXT]"),
        ("night light", "displays.night_light on or off"),
        ("refresh rate", "displays.set_mode display=TEXT mode=TEXT"),
    ] {
        let found = atmos(&format!("list {words}"));
        assert!(has(&found, line) && !has(&found, "cpu.usage"), "{words}: {found}");
    }
    // The window draws this one in its own way, and it is a setting like the others.
    assert!(atmos("list wallpaper").contains("  appearance.wallpaper  "));

    // What was recorded of a reading. Not all is.
    let past = atmos("history cpu.usage 1");
    assert!(past == "Nothing was recorded in that time.\n" || past.starts_with("cpu.usage\t"), "{past}");
    assert!(refused("history cpu.usage soon").contains("a number"));
    assert!(refused("history no.such").contains("no.such") && refused("history accounts.user").contains("no history"));

    // Settings, and what they can't be.
    assert_eq!(atmos("log"), "Nothing was changed yet.\n");
    let was = atmos("get idle.lock");
    assert_eq!(atmos("set idle.lock 900"), "idle.lock: 10 min → 15 min\n");
    assert_ne!(atmos("get idle.lock"), was);
    assert_eq!(atmos("set idle.stay_awake on"), "idle.stay_awake was that already.\n");
    // How the window shows things is a setting like the others.
    assert_eq!(atmos("set atmos.compact_sidebar on"), "atmos.compact_sidebar: Off → On\n");
    assert_eq!(atmos("get atmos.compact_sidebar"), "atmos.compact_sidebar\tOn\n");
    assert_eq!(atmos("undo"), "atmos.compact_sidebar: Off → On, undone\n");
    assert_eq!(atmos("get atmos.compact_sidebar"), "atmos.compact_sidebar\tOff\n");
    assert_eq!(atmos("set idle.dim 120"), "idle.dim: Never → 2 min\n");
    for (line, why) in [
        ("set idle.lock soon", "a number, not soon"),
        ("set idle.stay_awake maybe", "on or off, not maybe"),
        ("set idle.lok 1", "no setting called idle.lok"),
        ("set cpu.usage 1", "cpu.usage"),
        ("run hooks.set path=theme-set on=2", "on or off, not 2"),
        ("run hooks.gone", "no action called hooks.gone"),
    ] {
        let said = refused(line);
        assert!(said.contains(why), "{line}: {said}");
    }
}

/// What of a file couldn't be used is told beside what could.
#[test]
fn what_could_not_be_changed_is_told() {
    let home = Home::new("missed");
    let (_running, _) = MadeUp::obliging(&home);
    let looked = home.atmos(&["run", "omafile.use", "file=/data/omafile.md", "check=on"]);
    assert_eq!(looked, "This would change windows.border.\n");
    let said = home.atmos(&["run", "omafile.use", "file=/data/omafile.md", "check=off"]);
    let lines: Vec<_> = said.lines().collect();
    let missed = "Couldn't change security.firewall: not allowed in settings files and profiles.";
    assert_eq!(lines[..2], ["1 setting changed.", missed], "{said}");
}

/// What was changed is undone and made again, or kept, from the command line and by an agent.
#[test]
fn the_command_line_undoes_what_was_changed() {
    let home = Home::new("undoing");
    let (_running, root) = MadeUp::start(&home);
    let atmos = |line: &str| home.said(line);
    let refused = |line: &str| home.said_no(line);
    let was = atmos("get idle.lock");
    atmos("set idle.lock 900");
    atmos("set idle.dim 120");

    // Back and forth, the last one and any other.
    assert_eq!(atmos("undo"), "idle.dim: Never → 2 min, undone\n");
    assert_eq!(atmos("redo"), "idle.dim: Never → 2 min\n");
    let listed = atmos("log");
    let rows: Vec<Vec<&str>> = listed.lines().map(|line| line.split('\t').collect()).collect();
    assert_eq!(
        rows.iter().map(|row| row[2]).collect::<Vec<_>>(),
        ["idle.dim: Never → 2 min", "idle.lock: 10 min → 15 min"]
    );
    assert_eq!(atmos(&format!("undo {}", rows[1][0])), "idle.lock: 10 min → 15 min, undone\n");
    assert_eq!(atmos("get idle.lock"), was);
    assert!(refused(&format!("undo {}", rows[1][0])).contains("undone"));
    assert!(refused("undo 99").contains("99") || !refused("undo 99").is_empty());

    // Something for a list, which is undone by the same command.
    assert_eq!(atmos("run hooks.set path=theme-set on=off"), "hooks.set Theme set: On → Off\n");
    assert_eq!(atmos("undo"), "hooks.set Theme set: On → Off, undone\n");

    // What is undone by itself unless somebody keeps it.
    let desktop = fs::read_to_string(root.join("hyprland.json")).unwrap();
    let scaled = desktop.replace("\"scale\": 1.5667", "\"scale\": 2");
    assert_ne!(scaled, desktop);
    let effect = root.join("effects/omarchy-hyprland-monitor-scaling --monitor eDP-1 2");
    fs::create_dir_all(&effect).unwrap();
    fs::write(effect.join("hyprland.json"), scaled).unwrap();
    let tried = atmos("run displays.set_scale display=eDP-1 scale=2");
    assert!(tried.starts_with("displays.set_scale Built-in display: 1.57× → 2×\n"), "{tried}");
    let id = tried.split("atmos keep ").nth(1).unwrap_or_else(|| panic!("{tried}")).trim();
    assert!(!atmos(&format!("keep {id}")).contains("atmos keep"));
    assert!(!refused("keep").is_empty(), "nothing is on trial any more");

    // An agent sees the same.
    let ask = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"changes","arguments":{}}}"#;
    let out = home.run(Path::new("sh"), &["-c", &format!("echo '{ask}' | {} mcp", env!("CARGO_BIN_EXE_atmos"))]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("displays.set_scale"), "{out:?}");
}

/// A reset says what it would do, and does it once somebody agrees.
#[test]
fn a_reset_asks_first() {
    let home = Home::new("reset");
    let (_running, root) = MadeUp::start(&home);
    let atmos = Path::new(env!("CARGO_BIN_EXE_atmos"));
    let lock = || home.atmos(&["get", "idle.lock"]);
    let was = lock();
    home.atmos(&["set", "idle.lock", "900"]);
    let own = root.join("home/user/.config/atmos/atmosd.json");

    // Without a terminal it only tells.
    let out = home.run(atmos, &["reset"]);
    let (said, why) = (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap());
    assert!(said.contains("  set back idle.lock: 15 min → 10 min\n") && said.contains("  remove "), "{said}");
    assert!(!out.status.success() && why.contains("--yes") && lock() != was, "{why}");

    let said = home.atmos(&["reset", "--yes"]);
    assert!(said.contains("set back idle.lock"), "{said}");
    assert_eq!(lock(), was);
    assert!(!own.exists());
    assert!(!home.atmos(&["reset", "--yes"]).contains("idle.lock"));
}

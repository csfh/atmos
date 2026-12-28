//! What the sources keep to: what is shown and set of the system goes through atmosd, what the window needs only to be a
//! good window it reads by itself, it knows nothing of the settings that it shows, and no part of it names one that builds
//! on it.

use std::path::{Path, PathBuf};

/// All `.rs` files in a folder that are part of the program rather than of its tests.
fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found.retain(|path| !path.components().any(|part| part.as_os_str() == "tests") && !path.ends_with("tests.rs"));
}

/// What each file of the program says, without its comments and its tests, by its place in the folder.
fn programs() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 100, "{files:?}");
    let read = |file: PathBuf| {
        let text = std::fs::read_to_string(&file).unwrap();
        (file.strip_prefix(&src).unwrap().to_str().unwrap().to_string(), program(&text))
    };
    files.into_iter().map(read).collect()
}

/// The lines of a file without comments, and without each item that is only there for tests, wherever it stands.
fn program(text: &str) -> String {
    let depth = |line: &str| line.len() - line.trim_start().len();
    let mut kept = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]" {
            // An item ends on its first line, or on the first one after it that begins as far out.
            let ends = |next: &&str| depth(next) == depth(line) && next.ends_with([';', '}', ',']);
            lines.by_ref().find(ends);
        } else if !line.trim_start().starts_with("//") {
            kept.push(line.trim());
        }
    }
    kept.join("\n")
}

#[test]
fn only_what_is_for_tests_is_left_out() {
    let text = "#[cfg(test)]\nuse a::b;\nmod x {\n    #[cfg(test)]\n    fn c() {\n        d();\n    }\n    // e\n    fn f() {}\n}\n\
                #[cfg(test)]\nmod tests {\n    use g;\n}\nfn h() {}";
    assert_eq!(program(text), "mod x {\nfn f() {}\n}\nfn h() {}");
}

/// The ways that lead out of this program, by where they lead. A file, a program or a variable can tell of the system or
/// change it, and so can what is at the other end of a socket.
const FILES: &[&str] = &[
    "std::fs",
    "fs::",
    "File::",
    "OpenOptions",
    ".exists()",
    ".try_exists()",
    ".is_file()",
    ".is_dir()",
    ".is_symlink()",
    ".metadata()",
    ".symlink_metadata()",
    ".canonicalize()",
    ".read_dir()",
    ".read_link()",
];
const PROGRAMS: &[&str] = &["std::process", "process::", "Command::", ".spawn()", "current_exe", "\"/proc", "libc::"];
const SOCKETS: &[&str] =
    &["UnixStream", "UnixListener", "UnixDatagram", "TcpStream", "TcpListener", "UdpSocket", "ToSocketAddrs", "zbus"];
const VARIABLES: &[&str] = &["env::var", "var(\"", "home(\""];
/// Dialogs for files are atmosd's to open, as what is chosen is for a setting.
const DIALOGS: &[&str] = &["tx.open_", "tx.save_"];
const COMMANDS: &[&str] = &["cli::"];

/// Which of them each part may take. What isn't here takes none, and has what it knows of the system from atmosd.
const OUT: [(&str, &[&[&str]]); 13] = [
    // The window: the socket of atmosd, and what it reads by itself as only it needs that. This is how the desktop
    // looks, and the room that lists took in the last window. Rune sees to the rest, such as fonts and the clipboard.
    ("link/", &[SOCKETS]),
    ("desktop/", &[FILES, PROGRAMS, SOCKETS, VARIABLES]),
    ("memory/file.rs", &[FILES]),
    ("paths.rs", &[VARIABLES]),
    // The commands: the socket of atmosd, and what installs, starts, updates and shows the log of Atmos itself.
    ("cli/asking.rs", &[SOCKETS]),
    ("cli/folders.rs", &[FILES, PROGRAMS, VARIABLES]),
    ("cli/install/", &[FILES, PROGRAMS, VARIABLES]),
    ("cli/mcp.rs", &[PROGRAMS]),
    ("cli/original.rs", &[FILES, PROGRAMS]),
    ("cli/programs.rs", &[PROGRAMS]),
    ("cli/service/", &[FILES, PROGRAMS, SOCKETS]),
    ("cli/window/", &[FILES, PROGRAMS, SOCKETS, VARIABLES]),
    ("main.rs", &[PROGRAMS]),
];

/// What Atmos shows or sets of the system goes through atmosd, so what the window can do agents and the command line can
/// do as well.
#[test]
fn nothing_goes_around_atmosd() {
    let mut taken = Vec::new();
    for (name, program) in programs() {
        let own = OUT.iter().find(|(place, _)| name.starts_with(place));
        for line in program.lines() {
            // Which process this is tells nothing of the system.
            let line = line.replace("std::process::id()", "");
            for ways in [FILES, PROGRAMS, SOCKETS, VARIABLES, DIALOGS, COMMANDS] {
                let commands = ways == COMMANDS && (name.starts_with("cli/") || name == "main.rs");
                if commands || !ways.iter().any(|way| line.contains(way)) {
                    continue;
                }
                let may = own.is_some_and(|(_, may)| may.contains(&ways));
                assert!(may, "{name} goes around atmosd: {line}");
                taken.extend(own.map(|(place, _)| *place));
            }
        }
    }
    for (place, _) in OUT {
        assert!(taken.contains(&place), "{place} goes nowhere, so it needs no leave to");
    }
}

/// What the window reads of the desktop by itself is only for drawing the window: no setting is shown from it, and
/// nothing is changed that way.
#[test]
fn what_is_read_directly_is_only_for_drawing_the_window() {
    const CHANGES: [&str; 8] =
        ["\"set\"", "keyword", "/eval", "dispatch", "fs::write", "fs::rename", "fs::remove", "OpenOptions"];
    const DRAWS: [&str; 5] = ["desktop/", "state/mod.rs", "live/", "ui/window/", "window.rs"];
    // The field of the state, by itself or with one of its own after it, and not the ending of a launcher.
    let field = |program: &str| {
        program
            .split(".desktop")
            .skip(1)
            .any(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '"'))
    };
    let mut drawn = false;
    for (name, program) in programs() {
        let uses = field(&program) || program.contains("crate::desktop");
        assert!(!uses || DRAWS.iter().any(|place| name.starts_with(place)), "{name} shows what atmosd is to say");
        drawn |= uses && name.starts_with("ui/window/");
        for change in CHANGES.iter().filter(|_| name.starts_with("desktop/")) {
            assert!(!program.contains(change), "{name} is only to read, and has {change}");
        }
    }
    assert!(drawn, "nothing was found where the window is drawn, so this looks for the wrong thing");
}

/// The programs that are started by name, and where: to install, start and update Atmos itself, to close the original,
/// and to read what the window goes by.
const OWN: [(&str, &str); 6] = [
    ("gsettings", "desktop/preferences.rs"),
    ("systemctl", "cli/service/"),
    ("systemd-run", "cli/service/"),
    ("journalctl", "cli/service/"),
    ("sh", "cli/install/updating.rs"),
    ("quickshell", "cli/original.rs"),
];

/// Where a program is started by its path, which is one of Atmos.
const BY_PATH: [&str; 4] = ["cli/mcp.rs", "cli/install/installing.rs", "cli/service/starting.rs", "cli/window/anew.rs"];

/// The commands set nothing of the system by themselves either. Any other program is for atmosd to start.
#[test]
fn only_what_atmos_itself_needs_is_started() {
    let mut started = Vec::new();
    for (name, program) in programs() {
        for rest in program.split("Command::new(").skip(1) {
            let Some(named) = rest.strip_prefix('"').and_then(|rest| rest.split('"').next()) else {
                assert!(BY_PATH.contains(&&*name), "{name} starts a program without saying which");
                continue;
            };
            let own = OWN.iter().find(|(own, place)| *own == named && name.starts_with(place));
            started.push(own.unwrap_or_else(|| panic!("{name} goes around atmosd: it starts {named}")).0);
        }
    }
    assert!(OWN.iter().all(|(own, _)| started.contains(own)), "one of these is no longer started: {started:?}");
}

/// Of the program of atmosd too: what is there to be read or set is for the one that runs, over its socket.
#[test]
fn atmosd_is_only_started_to_serve() {
    let programs = programs().into_iter().filter(|(name, _)| BY_PATH.contains(&&**name));
    let mut told: Vec<String> = Vec::new();
    for (_, program) in programs {
        let words = program.split(".arg(\"").skip(1).filter_map(|rest| rest.split('"').next());
        told.extend(words.filter(|word| !word.starts_with('-')).map(String::from));
    }
    told.sort();
    assert_eq!(told, ["daemon", "mcp", "version"], "something is done by an atmosd that isn't the running one");
}

/// What there is to set, and all there is to say of it, comes from atmosd. The window only knows how some of it is
/// drawn, and the settings that are about itself.
#[test]
fn the_window_knows_no_settings() {
    let known = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
    let known: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(known).unwrap()).unwrap();
    let names: Vec<String> = known.as_object().unwrap().keys().map(|name| format!("\"{name}\"")).collect();
    assert!(names.len() > 100, "{names:?}");
    let mut drawn = 0;
    for (file, program) in programs().iter().filter(|(file, _)| !file.starts_with("cli/")) {
        for name in names.iter().filter(|name| program.contains(*name)) {
            let own = file.starts_with("state/") && name.starts_with("\"atmos.");
            assert!(own || file.starts_with("ui/drawings/"), "{file} knows of {name}");
            drawn += usize::from(!own);
        }
    }
    assert!(drawn > 0, "nothing was found where some are, so this looks for the wrong thing");
}

/// Each part of the program builds only on those before it, so that each can be read without those after it.
#[test]
fn no_part_names_one_that_builds_on_it() {
    const ORDER: [&[&str]; 10] = [
        &["paths", "alarm"],
        &["link"],
        &["feed", "theme", "memory"],
        &["desktop"],
        &["state"],
        &["ui"],
        &["live"],
        &["window"],
        &["cli"],
        &["main", "lib"],
    ];
    let place = |part: &str| ORDER.iter().position(|parts| parts.contains(&part));
    for (name, program) in programs() {
        let part = name.split(['/', '.']).next().unwrap();
        let own = place(part).unwrap_or_else(|| panic!("{part} has no place in the order"));
        for named in program.split("crate::").skip(1) {
            // One name, or several in braces.
            let names = match named.strip_prefix('{') {
                Some(several) => several.split('}').next().unwrap(),
                None => named.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap(),
            };
            for other in names.split(',').filter_map(|name| name.trim().split("::").next()) {
                let above = place(other).is_some_and(|other| other >= own);
                assert!(other == part || !above, "{name} names {other}, which builds on it or stands beside it");
            }
        }
    }
}

//! What the sources keep to: the window reaches nothing but atmosd, and no part of it names one that builds on it.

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

/// What reaches something other than atmosd: programs, files, other connections, and what the commands do.
const ELSEWHERE: [&str; 27] = [
    "process::Command",
    "Command::",
    ".spawn()",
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
    "UnixStream",
    "UnixListener",
    "UnixDatagram",
    "TcpStream",
    "TcpListener",
    "UdpSocket",
    "libc::",
    "zbus",
    "tx.open_",
    "tx.save_",
    "cli::",
];

/// All that does so and isn't a command: where it stands, what it says, and what it is for.
const KNOWN: [(&str, &str, &str); 14] = [
    ("metrics/link/", "UnixStream", "This is the socket of atmosd."),
    ("start.rs", "cli::run(&args)", "A command opens no window."),
    ("start.rs", "cli::service::wake()", "Without atmosd there is nothing to connect to."),
    ("start.rs", "cli::unopened(&error)", "Where no window opens, the terminal is told."),
    ("start.rs", "process::Command", "After an update the new program takes the place of the old one."),
    ("start.rs", "Command::new(program)", "The same."),
    ("start.rs", "current_exe().ok().filter(|program| program.is_file())", "The same."),
    ("paths.rs", "place.is_file().then_some(place)", "The same: whether there was an update."),
    ("paths.rs", ".find(|file| file.is_file())", "The atmosd that came with this program, for the commands."),
    ("single.rs", "use std::os::unix::fs::MetadataExt;", "Which program this is, so only the same shows its window."),
    ("single.rs", "std::fs::metadata(\"/proc/self/exe\")", "The same."),
    ("single.rs", "use crate::cli::Atmosd;", "Before there is a window, atmosd is asked for the open one."),
    ("state/dialogs/files.rs", "tx.", "The desktop's own dialogs, which only choose a path for atmosd."),
    ("state/dialogs/files.rs", "find(|dir| dir.is_dir())", "Where the one for a folder begins."),
];

/// The window reads and changes nothing by itself. Only the socket of atmosd leads out of it, so what it can do
/// agents and the command line can do as well.
#[test]
fn the_window_only_talks_to_atmosd() {
    let mut met = [false; KNOWN.len()];
    // The commands install atmosd, start it, and talk to it themselves.
    for (name, program) in programs().iter().filter(|(name, _)| !name.starts_with("cli/")) {
        for line in program.lines().filter(|line| ELSEWHERE.iter().any(|way| line.contains(way))) {
            let known = KNOWN.iter().position(|(file, says, _)| name.starts_with(file) && line.contains(says));
            met[known.unwrap_or_else(|| panic!("{name} goes around atmosd: {line}"))] = true;
        }
    }
    for ((file, says, _), met) in KNOWN.iter().zip(met) {
        assert!(met, "{file} no longer says {says}");
    }
}

/// Each part of the program builds only on those before it, so that each can be read without those after it. What a
/// page holds and what the window remembers go together.
#[test]
fn no_part_names_one_that_builds_on_it() {
    const ORDER: [&[&str]; 9] = [
        &["hub", "paths", "alarm"],
        &["phrases", "metrics"],
        &["theme", "memory", "scale", "arrange"],
        &["pages", "state"],
        &["ui"],
        &["live"],
        &["cli"],
        &["single"],
        &["start", "main", "lib"],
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
                let together = ["pages", "state"];
                let fine = other == part || together.contains(&other) && together.contains(&part);
                let above = place(other).is_some_and(|other| other >= own);
                assert!(fine || !above, "{name} names {other}, which builds on it or stands beside it");
            }
        }
    }
}

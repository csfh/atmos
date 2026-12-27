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
        let program = text.split("#[cfg(test)]\nmod tests {").next().unwrap().lines().map(str::trim);
        let lines: Vec<_> = program.filter(|line| !line.starts_with("//")).collect();
        (file.strip_prefix(&src).unwrap().to_str().unwrap().to_string(), lines.join("\n"))
    };
    files.into_iter().map(read).collect()
}

/// The window reads and changes nothing by itself. Only the socket of atmosd leads out of it, so what it can do
/// agents and the command line can do as well.
#[test]
fn the_window_only_talks_to_atmosd() {
    /// What reaches something else: programs, files, and other connections.
    const ELSEWHERE: [&str; 8] =
        ["Command::", ".spawn()", "fs::", "File::", "OpenOptions", "UnixListener", "UnixDatagram", "TcpStream"];
    /// What `atmos` does before its window opens and after it has closed: it finds out whether the one that is open
    /// is of the same version, and starts anew after an update.
    const ITSELF: [(&str, &str); 3] = [
        ("single.rs", "use std::os::unix::fs::MetadataExt;"),
        ("single.rs", "std::fs::metadata(\"/proc/self/exe\")"),
        ("start.rs", "Command::new(program)"),
    ];
    for (name, program) in programs() {
        // The commands that install atmosd, start it, and talk to it themselves.
        if name.starts_with("cli/") {
            continue;
        }
        for line in program.lines() {
            let known = ITSELF.iter().any(|(file, own)| name == *file && line.contains(own));
            assert!(known || !ELSEWHERE.iter().any(|way| line.contains(way)), "{name} goes around atmosd: {line}");
            let connects = line.contains("UnixStream") && !name.starts_with("metrics/link/");
            assert!(!connects, "{name} has a connection of its own: {line}");
            let commands = line.contains("cli::") && name != "start.rs" && line != "use crate::cli::Atmosd;";
            assert!(!commands, "{name} does what a command is for: {line}");
        }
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

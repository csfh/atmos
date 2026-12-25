//! Taking what is marked as Atmos's out of a file.

use std::path::Path;

/// `atmos:NAME WHICH` alone in a comment, as the original writes it.
pub(super) fn mark<'a>(line: &'a str, which: &str) -> Option<&'a str> {
    let line = line.trim();
    let comment = line.strip_prefix("--").or_else(|| line.strip_prefix('#'))?;
    let name = comment.trim().strip_prefix("atmos:")?.strip_suffix(which)?.strip_suffix(' ')?;
    (!name.contains(' ')).then_some(name)
}

/// The setting on a line of atmos.lua, which says so at its end.
fn marked_line(line: &str) -> Option<&str> {
    let (_, name) = line.trim_end().rsplit_once(" -- atmos:")?;
    (!name.is_empty() && !name.contains(char::is_whitespace)).then_some(name)
}

/// `text` without its marked blocks and lines, and their names. A block without an end is an error: where the
/// user's own lines begin again can't be known.
pub(super) fn unmarked(path: &Path, text: &str) -> Result<(String, Vec<String>), String> {
    let mut names = Vec::new();
    let mut kept: Vec<&str> = Vec::new();
    let mut lines = text.lines();
    let mut after_block = false;
    while let Some(line) = lines.next() {
        if let Some(name) = mark(line, "begin") {
            if !lines.any(|line| mark(line, "end") == Some(name)) {
                return Err(format!(
                    "{} has a line `{}` but no matching end, so nothing was changed. Fix that by hand first",
                    path.display(),
                    line.trim()
                ));
            }
            names.push(name.to_string());
            while kept.last().is_some_and(|line| line.trim().is_empty()) {
                kept.pop();
            }
            after_block = true;
            continue;
        }
        if let Some(name) = marked_line(line) {
            names.push(name.to_string());
            continue;
        }
        if after_block {
            if line.trim().is_empty() {
                continue;
            }
            if !kept.is_empty() {
                kept.push("");
            }
            after_block = false;
        }
        kept.push(line);
    }
    if names.is_empty() {
        return Ok((text.to_string(), names));
    }
    let mut rest = kept.join("\n");
    if !rest.is_empty() {
        rest.push('\n');
    }
    Ok((rest, names))
}

/// Whether nothing but the rules for the original's window is left of atmos.lua.
pub(super) fn only_the_window(text: &str) -> bool {
    let code = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("--"));
    code.into_iter().all(|line| line.starts_with(r#"o.window("dev.csfh.atmos""#))
}

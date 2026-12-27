//! What somebody may have wanted who asked for something that isn't there.

use serde_json::json;

use super::Atmosd;
use super::help::{HELP, commands};
use crate::Hub;

/// How a command is used, or one that is spelled nearly so, or the pages that the search leads to.
pub(super) fn instead(args: &[&str]) -> String {
    let first = args.first().copied().unwrap_or_default();
    // A page can be about these, too.
    let other = match first {
        "upgrade" => "update",
        "remove" => "uninstall",
        _ => "",
    };
    let known = commands().contains(&first);
    let meant = |command: &str| [first, other].contains(&command) || !known && resembles(command, first);
    let used = HELP.lines().filter(|line| command_of(line).is_some_and(meant));
    let mut lines: Vec<String> = used.map(Into::into).collect();
    if lines.is_empty() || !other.is_empty() {
        // In the columns of the help.
        lines.extend(pages(&args.join(" ")).map(|hub| format!("  atmos {:<18} {}", hub.slug(), hub.about())));
    }
    let all = "All commands and pages: atmos help";
    if lines.is_empty() { all.into() } else { format!("Did you mean:\n\n{}\n\n{all}", lines.join("\n")) }
}

/// The command that a line of the help is about.
fn command_of(line: &str) -> Option<&str> {
    line.strip_prefix("  atmos ")?.split(' ').next()
}

/// The first pages that a search finds something on, while atmosd is there to ask.
fn pages(words: &str) -> impl Iterator<Item = Hub> {
    /// More would be a list to read, and not an answer.
    const PAGES: usize = 3;
    let found = Atmosd::connect().and_then(|mut atmosd| atmosd.ask(json!({"op": "search", "key": words})).ok());
    let mut pages: Vec<Hub> = Vec::new();
    for result in found.iter().filter_map(|found| found["results"].as_array()).flatten() {
        let page = result["page"].as_str().and_then(Hub::from_slug);
        pages.extend(page.filter(|page| !pages.contains(page)));
    }
    pages.into_iter().take(PAGES)
}

/// Whether what was typed is the start of a command, or one but for a slip: a letter that is wrong, missing or too
/// many, or two that are swapped.
fn resembles(command: &str, typed: &str) -> bool {
    // A short word is nearly any other.
    if typed.chars().count() < 4 {
        return false;
    }
    if command.starts_with(typed) {
        return true;
    }
    let (a, b): (Vec<_>, Vec<_>) = (command.chars().collect(), typed.chars().collect());
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[same..], &b[same..]);
    let same = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count();
    match (&a[..a.len() - same], &b[..b.len() - same]) {
        ([a, b], [c, d]) => a == d && b == c,
        (a, b) => a.len() <= 1 && b.len() <= 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_is_forgiven() {
        for typed in ["instal", "insatll", "innstall", "instoll", "inst"] {
            assert!(resembles("install", typed), "{typed}");
        }
        for typed in ["ins", "uninstall", "sound", "isntlal"] {
            assert!(!resembles("install", typed), "{typed}");
        }
    }
}

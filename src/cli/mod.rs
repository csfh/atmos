//! `atmos` on the command line. Without a command it opens the window.

mod asking;
mod changes;
mod history;
mod install;
mod listing;
mod original;
mod reset;
pub(crate) mod service;

pub use asking::Atmosd;

use crate::hub::NavGroup;
use crate::pages::{find, resembles};
use crate::{Hub, paths};
use asking::get;

const HELP: &str = "\
Atmos, preferences for Omarchy

  atmos [PAGE]             open the window, on a page such as monitor or sound
        [--new-window]     open another window instead of showing the open one
  atmos search [WORDS...]  open the window at its search
  atmos install            install Atmos and its service for this user
        [--as NAME]        use another name for the command
  atmos update             get the newest release and install it
  atmos uninstall          remove Atmos and its service; settings and history stay
  atmos mcp                an MCP server, for agents that may read and change settings
  atmos version

Everything on the pages can be read and changed here, too:

  atmos list [WORDS...]    what there is to read, set and run: all of it, what begins with audio,
                           or what the search of the window finds for night light
  atmos get [NAME...]      print live readings, all of them if none is named
  atmos history NAME [HOURS]
                           how a reading went, over the last 24 hours if none are given
  atmos set NAME VALUE     change a setting, such as idle.lock 600
  atmos run NAME [ARGUMENT=VALUE...]
                           do something, such as services.restart name=sshd.service
  atmos log                what was changed, the latest first
  atmos undo [ID]          undo the last change, or the one with this number
  atmos redo [ID]          make the change again that was undone last, or this one
  atmos keep [ID]          keep a change that would be undone by itself, such as of a display
  atmos reset [--yes]      undo everything Atmos has changed, after asking

atmosd, which reads the machine and records history in the background:

  atmos service [status]   whether it is installed, running and recording
  atmos service install    start it at login, and now
  atmos service uninstall  stop it and don't start it at login
  atmos service start | stop | restart
  atmos service pause      keep it running, but stop recording history
  atmos service resume     record history again
  atmos service logs       show its log
";

/// The first words that are no page: all that the help has a line for.
fn commands() -> Vec<&'static str> {
    let named = |line: &'static str| {
        let word = line.strip_prefix("  atmos ")?.split(' ').next()?;
        word.starts_with(char::is_alphabetic).then_some(word)
    };
    let mut all: Vec<_> = HELP.lines().filter_map(named).chain(["help"]).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Runs the command in `args` and returns the exit code, or None when the window should open.
pub fn run(args: &[String]) -> Option<i32> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] => return None,
        ["help" | "--help" | "-h", ..] => {
            say!("{HELP}\n{}", pages());
            Ok(())
        }
        ["version" | "--version" | "-V"] => {
            say!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["install"] => install::install("atmos"),
        ["install", "--as", name] => install::install(name),
        ["update"] => install::update(),
        ["uninstall"] => install::uninstall(),
        ["reset"] => reset::run(false),
        ["reset", "--yes"] => reset::run(true),
        ["mcp"] => mcp(),
        ["service", ref words @ ..] if let Some(command) = service::command(words) => command(),
        ["list", ref words @ ..] => listing::list(&words.join(" ")),
        ["get", ref names @ ..] => get(names),
        ["history", name] => history::show(name, None),
        ["history", name, hours] => history::show(name, Some(hours)),
        ["set", name, value] => changes::set(name, value),
        ["run", name, ref given @ ..] => changes::run(name, given),
        ["log"] => changes::list(),
        [op @ ("undo" | "redo" | "keep")] => changes::turn(op, None),
        [op @ ("undo" | "redo" | "keep"), id] => changes::turn(op, Some(id)),
        ["search", ..] => return None,
        // For another window, and Rune's own, for snapshots and the like.
        [flag, ..] if flag.starts_with('-') => return None,
        [page, ..] if Hub::from_slug(page).is_some() => return None,
        _ => {
            eprintln!("atmos: no such command or page: atmos {}\n\n{}", args.join(" "), instead(&args));
            return Some(2);
        }
    };
    Some(match done {
        Ok(()) => 0,
        Err(reason) => {
            eprintln!("atmos: {reason}");
            1
        }
    })
}

/// Why there is no window, for who asked for one in a terminal. Mostly that is over SSH.
pub fn unopened(error: &str) -> String {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let wayland = set("WAYLAND_DISPLAY").is_some_and(|name| {
        // Its name may be a path, which then replaces the folder.
        let folder = set("XDG_RUNTIME_DIR").unwrap_or_default();
        std::os::unix::net::UnixStream::connect(std::path::Path::new(&folder).join(name)).is_ok()
    });
    if wayland || set("WAYLAND_SOCKET").is_some() || set("DISPLAY").is_some() {
        // Before that it says where in the code it was noticed.
        let why = error.rsplit(": ").next().unwrap_or(error);
        return format!("the window can't be opened: {why}");
    }
    "the window can't be opened, as this terminal has no desktop to open it on.\n\n\
     `atmos get` prints live readings, and `atmos help` lists what else works in a terminal."
        .into()
}

/// What each page is called here, those of a group on a line.
fn pages() -> String {
    let groups = NavGroup::ALL.iter().map(|&group| {
        let all: Vec<_> = Hub::in_group(group).map(Hub::slug).collect();
        format!("  {}", all.join(", "))
    });
    format!("Pages:\n\n{}", groups.collect::<Vec<_>>().join("\n"))
}

/// What somebody may have wanted who asked for something that isn't there: how a command is used, one that is
/// spelled nearly so, or the pages that the search in the window leads to.
fn instead(args: &[&str]) -> String {
    /// More would be a list to read, and not an answer.
    const PAGES: usize = 3;
    let uses = |line: &str, command: &str| {
        let rest = line.strip_prefix("  atmos ").and_then(|line| line.strip_prefix(command));
        rest.is_some_and(|rest| !rest.starts_with(char::is_alphabetic))
    };
    let first = args.first().copied().unwrap_or_default();
    let (known, asked) = (commands().contains(&first), args.join(" "));
    // A page can be about these, too.
    let other = match first {
        "upgrade" => "update",
        "remove" => "uninstall",
        _ => "",
    };
    let meant = |command: &&str| [first, other].contains(command) || !known && resembles(command, first);
    let commands: Vec<&str> = commands().into_iter().filter(meant).collect();
    let used = HELP.lines().filter(|line| commands.iter().any(|command| uses(line, command)));
    let mut lines: Vec<String> = used.map(Into::into).collect();
    if lines.is_empty() || !other.is_empty() {
        let mut found: Vec<Hub> = Vec::new();
        for hub in find(&asked).into_iter().map(|found| found.hub) {
            if !found.contains(&hub) {
                found.push(hub);
            }
        }
        // In the columns of the help.
        lines.extend(found.iter().take(PAGES).map(|hub| format!("  atmos {:<18} {}", hub.slug(), hub.description())));
    }
    let all = "All commands and pages: atmos help";
    if lines.is_empty() { all.into() } else { format!("Did you mean:\n\n{}\n\n{all}", lines.join("\n")) }
}

/// Becomes atmosd's MCP server. Its output belongs to the agent, so nothing else is said there.
fn mcp() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    if Atmosd::connect().is_none() {
        service::ready()?;
    }
    let atmosd = paths::atmosd().ok_or("atmosd is missing. It belongs next to atmos")?;
    Err(format!("{}: {}", atmosd.display(), std::process::Command::new(&atmosd).arg("mcp").exec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `atmos sound` opens the window there, and so does the slug of every other page.
    #[test]
    fn no_command_takes_the_name_of_a_page() {
        let commands = commands();
        assert!(["get", "mcp", "service", "version"].iter().all(|command| commands.contains(command)), "{commands:?}");
        for command in commands {
            assert!(Hub::from_slug(command).is_none(), "{command}");
        }
        for hub in Hub::ALL {
            assert_eq!(run(&[hub.slug().into()]), None, "{hub:?}");
        }
    }
}

//! `atmos` on the command line. Without a command it opens the window.
//!
//! All that reaches something other than atmosd is in here: installing and starting it, and what comes before and after
//! the window.

mod asking;
mod folders;
mod help;
mod install;
mod instead;
mod mcp;
mod original;
mod programs;
mod service;
mod typed;
pub mod window;

pub use asking::Atmosd;

use crate::Hub;

/// Does what this program was started for, and returns its exit code.
pub fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    command(&args).unwrap_or_else(|| ended(window::open(&args)))
}

/// The exit code of what is done, which says why if it failed.
fn ended(done: Result<(), String>) -> i32 {
    match done {
        Ok(()) => 0,
        Err(reason) => {
            eprintln!("atmos: {reason}");
            1
        }
    }
}

/// Runs the command in `args` and returns the exit code, or None when that is for the window.
fn command(args: &[String]) -> Option<i32> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] => return None,
        ["help" | "--help" | "-h", ..] => {
            say!("{}\n{}", help::HELP, help::pages());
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
        ["mcp"] => mcp::mcp(),
        ["service", ref words @ ..] if let Some(command) = service::command(words) => command(),
        ["reset", "--yes"] => typed::pass_on(&["reset"], true),
        ["reset", _, ..] => return Some(unknown(&args)),
        [first, ..] if typed::FOR_ATMOSD.contains(&first) => typed::pass_on(&args, false),
        ["search", ..] => return None,
        // For another window, and Rune's own, for snapshots and the like.
        [flag, ..] if flag.starts_with('-') => return None,
        [page, ..] if Hub::from_slug(page).is_some() => return None,
        _ => return Some(unknown(&args)),
    };
    Some(ended(done))
}

fn unknown(args: &[&str]) -> i32 {
    eprintln!("atmos: no such command or page: atmos {}\n\n{}", args.join(" "), instead::instead(args));
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `atmos sound` opens the window there, and so does the slug of every other page.
    #[test]
    fn no_command_takes_the_name_of_a_page() {
        let commands = help::commands();
        assert!(["get", "mcp", "service", "version"].iter().all(|command| commands.contains(command)), "{commands:?}");
        for command in typed::FOR_ATMOSD {
            assert!(commands.contains(&command), "the help has no {command}");
        }
        for command in commands {
            assert!(Hub::from_slug(command).is_none(), "{command}");
        }
        for hub in Hub::ALL {
            assert_eq!(command(&[hub.slug().into()]), None, "{hub:?}");
        }
    }
}

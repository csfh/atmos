//! `atmos help`: every command and every page.

use crate::Hub;

pub(super) const HELP: &str = "\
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
pub(super) fn commands() -> Vec<&'static str> {
    let named = |line: &'static str| {
        let word = line.strip_prefix("  atmos ")?.split(' ').next()?;
        word.starts_with(char::is_alphabetic).then_some(word)
    };
    let mut all: Vec<_> = HELP.lines().filter_map(named).chain(["help"]).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// What each page is called here, those of a group on a line.
pub(super) fn pages() -> String {
    let groups = Hub::GROUPS.iter().map(|(_, pages)| {
        let all: Vec<_> = pages.iter().map(|page| page.slug()).collect();
        format!("  {}", all.join(", "))
    });
    format!("Pages:\n\n{}", groups.collect::<Vec<_>>().join("\n"))
}

//! The programs that run, and what they are.

use crate::metrics::{Action, Call, SystemProcessesRow};
use crate::pages::lists::services::{NEEDED, telling_first};
use crate::pages::lists::{described, entries, in_memory, joined};
use crate::pages::{Button, Entry, Mark};
use crate::phrases::capital;
use crate::state::AppState;

/// What a program is called: as the app that it is, and then also by its own name, if that says
/// something else: `chrome` says nothing that "Google Chrome" doesn't, and `agy` does of "Antigravity". That
/// a file is a Windows program is nothing else.
pub(super) fn known_as<'a>(app: &'a str, program: &'a str) -> (&'a str, &'a str) {
    fn words(name: &str) -> impl Iterator<Item = &str> {
        name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty())
    }
    let bare = program.strip_suffix(".exe").unwrap_or(program);
    let said = |word: &str| words(app).any(|of| of.eq_ignore_ascii_case(word));
    match app {
        "" => (program, ""),
        _ if words(bare).all(said) => (app, ""),
        _ => (app, program),
    }
}

/// What ends with the desktop.
pub(crate) const CLOSES_ALL: &str = "The desktop closes, and every program on it. Unsaved work is lost.";

/// What the parts of the desktop are for, whose names say it to few, and what happens when one is ended, where that is
/// more than its own work. The first is short enough for the narrowest window.
fn part_of_desktop(program: &str) -> Option<(&'static str, Option<&'static str>)> {
    const SOUND: &str = "Sound, screen recording, and screen sharing stop. If sound doesn't come back, restart audio on the Sound page.";
    const SHELL: &str =
        "The bar, dock, notifications, and wallpaper close. If the bar doesn't come back, restart it on the Bar page.";
    const X11: &str = "Many games and older apps run in it. All of them close, and unsaved work is lost.";
    const GAME: &str = "The game that runs in it closes, and progress that isn't saved is lost.";
    const WINDOWS: &str = "The Windows programs that it runs close, and unsaved work is lost.";
    Some(match program {
        "Hyprland" => ("Window manager", Some(CLOSES_ALL)),
        "start-hyprland" => ("Starts Hyprland", Some(CLOSES_ALL)),
        "systemd" => ("Services", Some(CLOSES_ALL)),
        "quickshell" => ("Bar and notifications", Some(SHELL)),
        "Xwayland" => ("Games and old apps", Some(X11)),
        "wineserver" => ("Runs Windows apps", Some(WINDOWS)),
        "gamescope" | "gamescope-wl" => ("Shows a game", Some(GAME)),
        "pipewire" => ("Sound and recording", Some(SOUND)),
        "pipewire-pulse" => ("Sound of programs", Some(SOUND)),
        "wireplumber" => ("Sound devices", Some(SOUND)),
        "dbus-broker" | "dbus-broker-launch" | "dbus-daemon" => ("Connects programs", Some(NEEDED)),
        "systemd-journald" => ("System log", None),
        "dockerd" | "containerd" => ("Containers", None),
        "gnome-keyring-daemon" => ("Saved passwords", None),
        _ => return None,
    })
}

pub fn processes(s: &AppState) -> Vec<Entry> {
    let all = s.metrics.table::<SystemProcessesRow>();
    // Started twice, each with processes of its own.
    let twice = |r: &SystemProcessesRow| {
        let name = known_as(&r.app, &r.name).0;
        all.iter().any(|other| other.pid != r.pid && other.parts > 1.0 && known_as(&other.app, &other.name).0 == name)
    };
    entries(s, |r: SystemProcessesRow| {
        // A browser is one program and dozens of processes.
        let many = Some(r.parts as usize).filter(|parts| *parts > 1);
        let one = format!("process {}", r.pid);
        let others = |parts: usize| match parts - 1 {
            1 => "1 other".to_string(),
            n => format!("{n} others"),
        };
        let twin = many.is_some() && twice(&r);
        let which = match many {
            None => one,
            Some(parts) if twin => format!("{one} and {}", others(parts)),
            Some(parts) => format!("{parts} processes"),
        };
        let (name, also) = known_as(&r.app, &r.name);
        // Most are the user's own, which goes without saying.
        let user = if r.own { "" } else { &r.user };
        let (folder, place) = match r.folder.as_deref() {
            None => ("", String::new()),
            Some("~") => ("Home folder", " in your home folder".into()),
            Some(folder) => (folder, format!(" in {folder}")),
        };
        let part = part_of_desktop(&r.name);
        // There is one for the machine, and one for each who is logged in.
        let about = match part {
            Some(_) if r.name == "systemd" => {
                if r.own {
                    "Your services"
                } else {
                    "System services"
                }
            }
            Some((about, _)) => about,
            None => &telling_first(&described(&r.name, r.about.as_deref().unwrap_or_default())),
        };
        // First what tells one from another of its name, as the end is cut off where there is little room.
        let one_of_many = all
            .iter()
            .any(|other| (&other.name, &other.about, other.own) == (&r.name, &r.about, r.own) && other.pid != r.pid);
        let (first, then) = if one_of_many { (&*which, about) } else { (about, &*which) };
        let detail = capital(&joined(&[folder, first, then, also, user]));
        let entry = Entry::new(r.pid.clone(), name).detail(detail).weight(r.memory);
        let entry = Entry { placed: !folder.is_empty(), ..entry };
        // What the kernel has is not counted by process, which isn't the same as nothing.
        let memory = if r.memory > 0.0 { in_memory(r.memory) } else { String::new() };
        // One that keeps many threads busy has thousands, and there is room for five characters.
        let busy = if r.cpu < 99.95 { format!("{:.1}%", r.cpu) } else { format!("{:.0}%", r.cpu) };
        let entry = entry.value(busy).amount(memory).mark(Mark::App(r.icon.clone()));
        let asked = match many {
            Some(parts) if twin => format!("Process {}{place} and {} are asked to close", r.pid, others(parts)),
            Some(_) => "The program is asked to close".into(),
            None => format!("Process {}{place} is asked to close", r.pid),
        };
        let stopped = match many {
            Some(parts) if twin => format!("Process {}{place} and {} are stopped at once", r.pid, others(parts)),
            Some(parts) => format!("All {parts} of its processes are stopped at once"),
            None => format!("Process {}{place} is stopped at once", r.pid),
        };
        // Atmos itself needs its service.
        if !r.own || r.name == "atmosd" {
            return entry;
        }
        let (asked, stopped) = match part.and_then(|(_, ends)| ends) {
            Some(ends) => (ends.to_string(), ends.to_string()),
            None => (format!("{asked}. Unsaved work may be lost."), format!("{stopped}. Unsaved work is lost.")),
        };
        let end = Button::run("End", Call::new(Action::SystemEndProcess).with("pid", r.pid.clone()));
        let kill = Button::run("Force quit", Call::new(Action::SystemKillProcess).with("pid", r.pid.clone()));
        entry.button(end.confirm(asked)).button(kill.confirm(stopped))
    })
}

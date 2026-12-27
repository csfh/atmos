//! The programs that run, and what they are.

use crate::metrics::{Action, Call, SystemProcessesRow};
use crate::pages::lists::services::telling_first;
use crate::pages::lists::{described, entries, in_memory};
use crate::pages::{Button, Detail, Entry, Mark};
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
        let about = match r.role.as_deref() {
            Some(role) => role.into(),
            None => telling_first(&described(&r.name, r.about.as_deref().unwrap_or_default())),
        };
        // First what tells one from another of its name, as the end is cut off where there is little room.
        let one_of_many = all
            .iter()
            .any(|other| (&other.name, &other.about, other.own) == (&r.name, &r.about, r.own) && other.pid != r.pid);
        let (first, then) = if one_of_many { (which.into(), about) } else { (about, which.into()) };
        let detail = Detail::from(folder).and(first).and(then).and(also).and(user).capital();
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
        let (asked, stopped) = match r.ending.clone() {
            Some(ending) => (ending.clone(), ending),
            None => (format!("{asked}. Unsaved work may be lost."), format!("{stopped}. Unsaved work is lost.")),
        };
        let end = Button::run("End", Call::new(Action::SystemEndProcess).with("pid", r.pid.clone()));
        let kill = Button::run("Force quit", Call::new(Action::SystemKillProcess).with("pid", r.pid.clone()));
        entry.button(end.confirm(asked)).button(kill.confirm(stopped))
    })
}

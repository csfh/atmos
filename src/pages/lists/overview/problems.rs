//! What is wrong with this machine.

use crate::hub::Hub;
use crate::metrics::{Action, Call, DiagnosticsProblemsRow, Metric};
use crate::pages::lists::device::{show_usage, volume, volumes};
use crate::pages::lists::services::{mends, service_title};
use crate::pages::lists::{entries, joined, storage};
use crate::pages::{Button, Does, Entry, Mark, label};
use crate::state::AppState;
use crate::ui::kit::{capital, sentence};

/// What is wrong. What is ignored comes last, and quietly.
pub fn problems(s: &AppState) -> Vec<Entry> {
    let mut all = entries(s, |r: DiagnosticsProblemsRow| {
        // atmosd tells what kind of thing it is before its name.
        let leads = match r.name.split_once(' ') {
            Some(("disk", disk)) if disk.starts_with('/') => Some((Metric::DisksMounted, String::new())),
            Some(("disk", _)) => Some((Metric::DisksDrives, String::new())),
            // One of hundreds.
            Some((table, name)) => Metric::from_name(table).map(|table| (table, service_title(name))),
            None => Metric::from_name(&r.name).map(|metric| (metric, String::new())),
        };
        let title = match r.name.split_once(' ') {
            Some(("services.system" | "services.user", service)) => service_title(service),
            Some(("disk", path)) if path.starts_with('/') => format!("Disks: {}", volume(path)),
            Some(("disk", disk)) => format!("Disks: {disk}"),
            Some(("Hyprland", place)) => configured(place),
            Some(_) => r.name.clone(),
            None => setting(&r.name),
        };
        let key = crate::pages::problem_key(&r.name, &r.reason);
        let ignored = s.prefs.ignores(&key);
        let row = r.name.split_once(' ').map(|(_, row)| row);
        let leads = leads.and_then(|(metric, sought)| {
            let mut home = crate::pages::home_of(metric)?;
            // To the very row, as others of the list may be fine.
            home.thing = home.key.as_ref().zip(row).map(|(list, row)| crate::pages::Thing {
                place: format!("{list} {row}"),
                name: sought.clone(),
                look: crate::pages::Look::Page,
            });
            Some((home, sought))
        });
        let page = leads.as_ref().map_or(Hub::Diagnostics, |(home, _)| home.hub);
        // What can't be read on this page isn't counted, and is gone on the next.
        let lasts = r.name.contains(' ');
        let reason = r.reason.replace(" % full", "% full");
        // Few know which of their files are on which drive.
        const COPY: &str = " Copy what matters off it soon.";
        let reason = match reason.strip_suffix(COPY).zip(r.holds.as_deref()) {
            Some((failing, holds)) => format!("{failing} Back up {} soon.", volumes(holds.lines())),
            None => reason,
        };
        // Of a large disk a few percent are a lot.
        let left = r.free.map(|free| format!("{} free", storage(free))).unwrap_or_default();
        let reason = joined(&[&reason, &left]);
        let reason = if lasts { capital(&reason) } else { sentence(&format!("Couldn't be read: {reason}")) };
        // What its own page has for it, without going there.
        let asides = match r.name.split_once(' ') {
            Some((table @ ("services.system" | "services.user"), service)) => {
                mends(table == "services.user", service).into()
            }
            Some(("disk", path)) if r.explorable == Some(true) => vec![show_usage(path)],
            _ => Vec::new(),
        };
        let entry = Entry::new(r.name, title).detail(reason).alert(lasts && !ignored);
        let entry = Entry { leads, asides, ..entry.mark(Mark::Page(page)) };
        if !lasts {
            return entry;
        }
        let entry = entry.button(Button {
            label: if ignored { "Stop ignoring" } else { "Ignore" }.into(),
            does: Does::Ignore(key),
            confirm: None,
            tells: String::new(),
            of: "",
            title: None,
            fields: Vec::new(),
            asks: None,
            danger: false,
        });
        // In the user's own files. Once one is saved, Hyprland reads it again.
        match r.file {
            Some(file) => entry.button(Button::run("Edit", Call::new(Action::DiagnosticsEdit).with("file", file))),
            None => entry,
        }
    });
    all.sort_by_key(|entry| !entry.alert);
    all
}

/// Where in Hyprland's configuration a mistake is: `input.lua:12`, or only a number if it doesn't say.
fn configured(place: &str) -> String {
    match place.rsplit_once(':') {
        Some((file, line)) => format!("Hyprland: {file}, line {line}"),
        None if place == "1" => CONFIGURATION.into(),
        None if place.parse::<u32>().is_ok() => format!("{CONFIGURATION} ({place})"),
        None => format!("Hyprland: {place}"),
    }
}

pub const CONFIGURATION: &str = "Hyprland's configuration";

/// What the pages call the metric or action with this name, or the name in words.
pub(crate) fn setting(name: &str) -> String {
    let shown = || Metric::from_name(name).and_then(crate::pages::shown_as);
    label(name).or_else(shown).unwrap_or_else(|| crate::pages::titled(&name.replace(['.', '_'], " ")))
}

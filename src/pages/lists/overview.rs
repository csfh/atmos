//! What Sentinel, Monitor and Diagnostics list.

use std::net::IpAddr;

use super::device::{show_usage, volume, volumes};
use super::services::{NEEDED, mends, service_title, telling_first};
use super::{described, entries, in_memory, joined, storage, whole};
use crate::hub::Hub;
use crate::metrics::{
    Action, Call, DiagnosticsProblemsRow, HardwareGraphicsRow, Metric, NetworkListeningRow, Reading,
    SystemProcessesRow, Unit,
};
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
pub(super) fn setting(name: &str) -> String {
    let shown = || Metric::from_name(name).and_then(crate::pages::shown_as);
    label(name).or_else(shown).unwrap_or_else(|| crate::pages::titled(&name.replace(['.', '_'], " ")))
}

/// What a program is called: as the app that it is, and then also by its own name, if that says
/// something else: `chrome` says nothing that "Google Chrome" doesn't, and `agy` does of "Antigravity". That
/// a file is a Windows program is nothing else.
fn known_as<'a>(app: &'a str, program: &'a str) -> (&'a str, &'a str) {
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
pub(super) const CLOSES_ALL: &str = "The desktop closes, and every program on it. Unsaved work is lost.";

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

/// What a port is for, where it isn't one of the user's own programs that has it.
fn usual(port: f64) -> Option<&'static str> {
    Some(match port as u32 {
        22 => "SSH",
        53 => "DNS",
        67 | 68 | 546 | 547 => "DHCP",
        80 | 443 => "a web server",
        123 => "time",
        631 => "printing",
        5353 | 5355 => "device discovery",
        41641 => "Tailscale",
        51820 => "WireGuard",
        _ => return None,
    })
}

/// A program that waits for others is no trouble in itself. It is one where nothing keeps them off.
/// What is open comes first. A program is there once for each reach, as a game has dozens of ports, and they
/// come and go. It is in the order of its name then, so that no rows change places. Of others' programs only the
/// service is known. The ports that nobody is known to have may be of different programs, and stay apart.
pub fn ports(s: &AppState) -> Vec<Entry> {
    let unguarded = s.metrics.flag(Metric::SecurityFirewall) == Some(false);
    let owner = |r: &NetworkListeningRow| if r.program.is_empty() { r.service.clone() } else { r.program.clone() };
    let mut all = s.metrics.table::<NetworkListeningRow>();
    all.sort_by_cached_key(|r| (!r.open, r.address != "Everywhere", owner(r).to_lowercase()));
    let mut groups: Vec<(NetworkListeningRow, Vec<u32>, Vec<String>)> = Vec::new();
    for r in all {
        let (port, protocol) = (r.port as u32, r.protocol.clone());
        let same = |had: &NetworkListeningRow| {
            (&had.program, &had.service, had.open, &had.address) == (&r.program, &r.service, r.open, &r.address)
                && (!owner(&r).is_empty() || had.port == r.port)
        };
        let Some((_, ports, protocols)) = groups.iter_mut().find(|(had, ..)| same(had)) else {
            groups.push((r, vec![port], vec![protocol]));
            continue;
        };
        if !ports.contains(&port) {
            ports.push(port);
        }
        if !protocols.contains(&protocol) {
            protocols.push(protocol);
        }
    }
    let entry = |(r, mut ports, mut protocols): (NetworkListeningRow, Vec<u32>, Vec<String>)| {
        ports.sort();
        protocols.sort();
        let usual = usual(r.port).filter(|_| ports.len() == 1);
        // One for all that listen, not one of this machine. No program has that by chance.
        let shared = r.address.parse::<IpAddr>().is_ok_and(|address| address.is_multicast());
        let (program, what_for) = match usual {
            what if !r.program.is_empty() => {
                let what = what.filter(|_| shared).map_or(String::new(), capital);
                (known_as(&r.app, &r.program).0.to_string(), what)
            }
            // Few know what is behind a name such as "avahi-daemon". That of "sshd" says it.
            what if !r.service.is_empty() => {
                let what = what.filter(|what| !r.service.to_lowercase().contains(&what.to_lowercase()));
                (r.service.clone(), what.map_or(String::new(), capital))
            }
            Some(what) => (format!("A system program, usually {what}"), String::new()),
            None => ("A system program".into(), String::new()),
        };
        let everywhere = r.open && r.address == "Everywhere";
        let at = format!("Open at {}", r.address);
        let from = match everywhere {
            true if unguarded => "Open to the network, and the firewall is off",
            true => "Open to the network",
            false if !r.open => "This machine only",
            false if shared => "Open to the network",
            false => &at,
        };
        let (value, range) = match ports[..] {
            [one] => (format!("Port {one}"), String::new()),
            [one, other] => (format!("Ports {one} and {other}"), String::new()),
            // More of them would be in the way, and say little.
            _ => (format!("{} ports", ports.len()), format!("{} to {}", ports[0], ports[ports.len() - 1])),
        };
        // It is still the same row with another port.
        let key = if owner(&r).is_empty() { r.id } else { format!("{} {}", owner(&r), r.address) };
        let entry = Entry::new(key, program).detail(joined(&[&what_for, from, &protocols.join(" and "), &range]));
        entry.mark(Mark::Reach { open: r.open }).value(value).alert(everywhere && unguarded)
    };
    groups.into_iter().map(entry).collect()
}

/// What each sensor measures, and how hot it may get, for those that say so. One that is as hot is a problem.
pub fn temperatures(s: &AppState) -> Vec<Entry> {
    let (now, limits) = (s.metrics.get(Metric::SensorsTemperature), s.metrics.get(Metric::SensorsLimits));
    let all = each(s, Metric::SensorsTemperature);
    // On some machines none does.
    if limits.numbers().next().is_none() {
        return all;
    }
    let entry = |entry: Entry| {
        let of = |reading: &Reading| reading.numbers().find(|(name, _)| *name == entry.key).map(|(_, v)| v);
        let limit = of(limits);
        let hot = of(now).zip(limit).is_some_and(|(now, limit)| now >= limit);
        entry.amount(limit.map_or(String::new(), |v| Unit::Celsius.format(v))).alert(hot)
    };
    all.into_iter().map(entry).collect()
}

pub fn fans(s: &AppState) -> Vec<Entry> {
    each(s, Metric::SensorsFans)
}

/// How much of its own memory each graphics card uses, of all that it has where that is known.
pub fn graphics_memory(s: &AppState) -> Vec<Entry> {
    let cards = s.metrics.table::<HardwareGraphicsRow>();
    let of = |entry: Entry| {
        let used = s.metrics.get(Metric::GpuMemoryUsed).numbers().find(|(name, _)| *name == entry.key)?.1;
        let all = cards.iter().find(|card| card.name == entry.key)?.memory.filter(|all| *all >= used && *all > 0.0)?;
        let value = format!("{} of {}", entry.value, whole(in_memory(all)));
        Some(Entry { level: Some(used / all), ..entry }.value(value))
    };
    each(s, Metric::GpuMemoryUsed).into_iter().map(|entry| of(entry.clone()).unwrap_or(entry)).collect()
}

/// What each of several of a kind reads now, such as every fan.
fn each(s: &AppState, metric: Metric) -> Vec<Entry> {
    let unit = metric.unit().unwrap_or(Unit::Count);
    let entry = |(name, v): (&str, f64)| {
        let value = if unit == Unit::Rpm && v == 0.0 { "Stopped".into() } else { unit.format(v) };
        // In the order of what can be read, or those that say the same would change places all the time.
        Entry::new(name, name).value(value).weight(v.round())
    };
    s.metrics.get(metric).numbers().map(entry).collect()
}

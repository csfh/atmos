//! The rows of the lists on the pages, from the tables atmosd reports.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::{Button, Does, Entry, Found, Mark, Pick, Slide, Strength, label, logged, write};
use crate::arrange;
use crate::hub::Hub;
use crate::metrics::{
    Action, AgentsInstalledRow, AppsInstalledRow, AppsStartupRow, AtmosChangesRow, BluetoothDevicesRow,
    BluetoothNearbyRow, Call, DiagnosticsProblemsRow, DisksDrivesRow, DisksMountedRow, DisplaysConnectedRow,
    DisplaysLightRow, DriversFirmwareRow, EnvironmentVariablesRow, HardwareGraphicsRow, HardwareMemoryRow,
    HooksScriptsRow, InputDevicesRow, KeysShortcutsRow, Kind, Metric, NetworkInterfacesRow, NetworkListeningRow,
    NetworkVpnsRow, NetworkWifiNetworksRow, Offered, ProfilesSavedRow, Row, ServicesSystemRow, ServicesUserRow,
    SoftwarePackagesRow, SoftwareUpdatesRow, SystemProcessesRow, Unit, Value, WorkspacesOpenRow, WorkspacesRulesRow,
    span,
};
use crate::state::{AppState, Field, Lever};
use crate::ui::kit::sentence;

fn entries<R: Row>(s: &AppState, entry: impl Fn(R) -> Entry) -> Vec<Entry> {
    s.metrics.table::<R>().into_iter().map(entry).collect()
}

/// Joins what there is.
fn joined(parts: &[&str]) -> String {
    parts.iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

fn bytes(v: f64) -> String {
    Unit::Bytes.format(v)
}

// Overview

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
            Some(_) => r.name.clone(),
            None => setting(&r.name),
        };
        let key = super::problem_key(&r.name, &r.reason);
        let ignored = s.prefs.ignores(&key);
        let row = r.name.split_once(' ').map(|(_, row)| row);
        let leads = leads.and_then(|(metric, sought)| {
            let mut home = super::home_of(metric)?;
            // To the very row, as others of the list may be fine.
            home.thing = home.key.as_ref().zip(row).map(|(list, row)| super::Thing {
                place: format!("{list} {row}"),
                name: sought.clone(),
                look: super::Look::Page,
            });
            Some((home, sought))
        });
        let page = leads.as_ref().map_or(Hub::Diagnostics, |(home, _)| home.hub);
        // What can't be read on this page isn't counted, and is gone on the next.
        let lasts = r.name.contains(' ');
        let reason = r.reason.replace(" % full", "% full");
        let reason = if lasts { sentence(&reason) } else { format!("Couldn't be read: {reason}") };
        let entry = Entry::new(r.name, title).detail(reason).alert(lasts && !ignored);
        let entry = Entry { leads, ..entry.mark(Mark::Page(page)) };
        if !lasts {
            return entry;
        }
        entry.button(Button {
            label: if ignored { "Stop ignoring" } else { "Ignore" }.into(),
            does: Does::Ignore(key),
            confirm: None,
            title: None,
            fields: Vec::new(),
            asks: None,
            danger: false,
        })
    });
    all.sort_by_key(|entry| !entry.alert);
    all
}

/// What the pages call the metric or action with this name, or the name in words.
fn setting(name: &str) -> String {
    let shown = || Metric::from_name(name).and_then(super::shown_as);
    label(name).or_else(shown).unwrap_or_else(|| super::titled(&name.replace(['.', '_'], " ")))
}

/// What a program is called: as the app that it is, and then also by its own name, if that says
/// something else.
fn known_as<'a>(app: &'a str, program: &'a str) -> (&'a str, &'a str) {
    match app {
        "" => (program, ""),
        _ if app.eq_ignore_ascii_case(program) => (app, ""),
        _ => (app, program),
    }
}

pub fn processes(s: &AppState) -> Vec<Entry> {
    entries(s, |r: SystemProcessesRow| {
        // A browser is one program and dozens of processes.
        let many = Some(r.parts as usize).filter(|parts| *parts > 1);
        let one = format!("process {}", r.pid);
        let which = many.map_or(one, |parts| format!("{parts} processes"));
        let (name, also) = known_as(&r.app, &r.name);
        let entry = Entry::new(r.pid.clone(), name).detail(joined(&[also, &r.user, &which])).weight(r.memory);
        let entry = entry.value(format!("{:.1}%", r.cpu)).amount(bytes(r.memory)).mark(Mark::App(r.icon.clone()));
        let asked = match many {
            Some(_) => "The program is asked to close".into(),
            None => format!("Process {} is asked to close", r.pid),
        };
        let stopped = match many {
            Some(parts) => format!("All {parts} of its processes are stopped at once"),
            None => format!("Process {} is stopped at once", r.pid),
        };
        if !r.own {
            return entry;
        }
        let end = Button::run("End", Call::new(Action::SystemEndProcess).with("pid", r.pid.clone()));
        let kill = Button::run("Force quit", Call::new(Action::SystemKillProcess).with("pid", r.pid.clone()));
        entry
            .button(end.confirm(format!("{asked}. What it hasn't saved may be lost.")))
            .button(kill.confirm(format!("{stopped}. What it hasn't saved is lost.")))
    })
}

/// What a port is for, where the kernel doesn't say whose it is: it tells only of the user's own
/// programs.
fn usual(port: f64) -> Option<&'static str> {
    Some(match port as u32 {
        22 => "SSH",
        53 => "DNS",
        67 | 68 | 546 | 547 => "DHCP",
        80 | 443 => "a web server",
        123 => "time",
        631 => "printing",
        5353 | 5355 => "finding devices nearby",
        41641 => "Tailscale",
        51820 => "WireGuard",
        _ => return None,
    })
}

/// A program that waits for others is no trouble in itself. It is one where nothing keeps them off.
/// What is open comes first, and a port that is open in several ways is there once for each reach.
pub fn ports(s: &AppState) -> Vec<Entry> {
    let unguarded = s.metrics.flag(Metric::SecurityFirewall) == Some(false);
    let mut all = s.metrics.table::<NetworkListeningRow>();
    all.sort_by_key(|r| (!r.open, r.address != "Everywhere"));
    let mut once: Vec<NetworkListeningRow> = Vec::new();
    for r in all {
        let same = |o: &&mut NetworkListeningRow| {
            (o.port, &o.program, o.open, &o.address) == (r.port, &r.program, r.open, &r.address)
        };
        match once.iter_mut().find(same) {
            Some(had) if had.protocol == r.protocol => {}
            Some(had) => had.protocol = format!("{} and {}", had.protocol, r.protocol),
            None => once.push(r),
        }
    }
    let entry = |r: NetworkListeningRow| {
        let program = match usual(r.port) {
            _ if !r.program.is_empty() => known_as(&r.app, &r.program).0.to_string(),
            Some(what) => format!("A system program, usually {what}"),
            None => "A system program".into(),
        };
        let everywhere = r.open && r.address == "Everywhere";
        let from = match everywhere {
            true if unguarded => "Open to the network, and the firewall is off",
            true => "Open to the network",
            false if !r.open => "This machine only",
            false => &r.address,
        };
        let entry = Entry::new(r.id, program).detail(joined(&[from, &r.protocol])).mark(Mark::Reach { open: r.open });
        entry.value(format!("Port {:.0}", r.port)).alert(everywhere && unguarded)
    };
    once.into_iter().map(entry).collect()
}

pub fn sensors(s: &AppState) -> Vec<Entry> {
    let of = |metric: Metric, what: &'static str| {
        let unit = metric.unit().unwrap_or(Unit::Count);
        s.metrics.get(metric).numbers().map(move |(name, v)| {
            let value = if unit == Unit::Rpm && v == 0.0 { "Not turning".into() } else { unit.format(v) };
            Entry::new(format!("{} {name}", metric.name()), name).detail(what).value(value)
        })
    };
    let all = of(Metric::SensorsTemperature, "").chain(of(Metric::SensorsFans, "Fan"));
    all.chain(of(Metric::GpuMemoryUsed, "Graphics memory in use")).collect()
}

// Look

pub fn displays(s: &AppState) -> Vec<Entry> {
    let mut all = s.metrics.table::<DisplaysConnectedRow>();
    // As they stand in the drawing above, with those that are off last.
    all.sort_by(|a, b| b.on.cmp(&a.on).then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y)));
    // One alone has its brightness further down, where it needs no name.
    let light = super::is_apart(s, Metric::DisplaysBrightness);
    let entry = |r: DisplaysConnectedRow| {
        let slide = light.then(|| Lever::of(Metric::DisplaysBrightness, &r.name));
        let slide = slide.map(|lever| Slide {
            label: "Brightness",
            value: s.level(&lever),
            lever,
            none: "This display doesn't say",
        });
        let title = if r.title.is_empty() { r.name.clone() } else { r.title };
        let entry = Entry::new(r.name.clone(), title).detail(joined(&[&r.name, if r.on { "" } else { "Off" }]));
        if !r.on {
            return entry;
        }
        let entry = Entry { slide, ..entry };
        let pick = |label, now: String, options: Vec<Offered>, choose: fn(&str, &str) -> Call| {
            let display = r.name.clone();
            Pick { label, now, options, choose: Rc::new(move |value| choose(&display, value)), goes_back: false }
        };
        let mode = |mode: &str| Offered::new(mode, mode_name(mode));
        let words = |all: &str, name: fn(&str) -> String| all.split(' ').map(|v| Offered::new(v, name(v))).collect();
        entry
            .pick(pick("Resolution", r.mode, r.modes.split(' ').map(mode).collect(), |display, mode| {
                Call::new(Action::DisplaysSetMode).with("display", display).with("mode", mode)
            }))
            .pick(pick("Scale", format!("{}", r.scale), words(&r.scales, |v| format!("{v}×")), |display, scale| {
                Call::new(Action::DisplaysSetScale).with("display", display).with("scale", scale)
            }))
            .pick(pick(
                "Rotation",
                r.rotation,
                words("0 90 180 270", |v| if v == "0" { "None".into() } else { format!("{v}°") }),
                |display, rotation| {
                    Call::new(Action::DisplaysSetRotation).with("display", display).with("rotation", rotation)
                },
            ))
    };
    all.into_iter().map(entry).collect()
}

/// `6016x3384@60` as `6016 × 3384 at 60 Hz`.
fn mode_name(mode: &str) -> String {
    let (size, rate) = mode.split_once('@').unwrap_or((mode, ""));
    format!("{} at {rate} Hz", size.replace('x', " × "))
}

/// What to call a display. Two of one model are told apart by where they are plugged in.
pub fn display_name(d: &DisplaysConnectedRow, all: &[DisplaysConnectedRow]) -> String {
    match all.iter().filter(|other| other.title == d.title).count() {
        _ if d.title.is_empty() => d.name.clone(),
        1 => d.title.clone(),
        _ => format!("{} ({})", d.title, d.name),
    }
}

/// The ten workspaces the keys reach, and any other that has a rule.
pub fn workspaces(s: &AppState) -> Vec<Entry> {
    const ANYWHERE: &str = "-";
    let rules = s.metrics.table::<WorkspacesRulesRow>();
    let open = s.metrics.table::<WorkspacesOpenRow>();
    let displays = s.metrics.table::<DisplaysConnectedRow>();
    if displays.is_empty() {
        return Vec::new();
    }
    let mut names: Vec<String> = (1..=10).map(|n| n.to_string()).collect();
    names.extend(rules.iter().map(|r| r.workspace.clone()).filter(|w| w.parse().is_ok_and(|n: u32| n > 10)));
    let entry = |name: String| {
        let rule = rules.iter().find(|r| r.workspace == name);
        let windows = open.iter().find(|w| w.name == name).map_or(0.0, |w| w.windows);
        let detail = match windows as u32 {
            0 => String::new(),
            1 => "1 window".into(),
            n => format!("{n} windows"),
        };
        let display = rule.map_or("", |r| r.display.as_str());
        let persistent = rule.is_some_and(|r| r.persistent);
        let entry = Entry::new(name.clone(), format!("Workspace {name}")).detail(detail);
        if rule.is_some_and(|r| !r.removable && (r.persistent || !r.display.is_empty())) {
            let place = match displays.iter().find(|d| d.name == display) {
                Some(d) => display_name(d, &displays),
                None if display.is_empty() => "Kept open".into(),
                None => display.into(),
            };
            return entry.value(format!("{place}, in your own configuration"));
        }
        let mut options = vec![Offered::new(ANYWHERE, "Any display")];
        options.extend(displays.iter().map(|d| Offered::new(d.name.clone(), display_name(d, &displays))));
        let assign = |workspace: &str, display: &str, kept: bool| {
            let call = Call::new(Action::WorkspacesAssign).with("workspace", workspace);
            call.with("display", display).with("persistent", kept)
        };
        let workspace = name.clone();
        let entry = entry.pick(Pick {
            label: "Display",
            now: if display.is_empty() { ANYWHERE.into() } else { display.into() },
            options,
            // One that is kept when empty is so on another display, too.
            choose: Rc::new(move |display| match display {
                ANYWHERE => Call::new(Action::WorkspacesRelease).with("workspace", workspace.as_str()),
                _ => assign(&workspace, display, persistent),
            }),
            goes_back: true,
        });
        if display.is_empty() {
            return entry;
        }
        entry.switch("Keep it when empty", persistent, assign(&name, display, !persistent))
    };
    names.into_iter().map(entry).collect()
}

/// What a profile would change: one setting by its name, and more by the pages that they are on.
fn would_change(settings: &[String]) -> String {
    if let [one] = settings {
        return format!("Changes {one}");
    }
    let mut pages: Vec<_> = settings.iter().map(|name| name.split(": ").next().unwrap_or(name)).collect();
    pages.dedup();
    format!("{} changes: {}", settings.len(), super::few(&pages))
}

pub fn profiles(s: &AppState) -> Vec<Entry> {
    entries(s, |r: ProfilesSavedRow| {
        let call = |action| Call::new(action).with("name", r.name.clone());
        let differs: Vec<_> = r.differs.split_whitespace().map(setting).collect();
        let entry = Entry::new(r.name.clone(), r.name.clone()).detail(match r.settings {
            _ if !differs.is_empty() => would_change(&differs),
            1.0 => "1 setting".to_string(),
            n => format!("{n:.0} settings"),
        });
        let entry = match r.active {
            true => entry.value("In use"),
            false => entry.button(Button::run("Use", call(Action::ProfilesUse))).button(
                Button::run("Update", call(Action::ProfilesUpdate))
                    .confirm("The profile gets your settings as they are now, in place of its own."),
            ),
        };
        entry.button(
            Button::run("Remove", call(Action::ProfilesRemove))
                .confirm("The profile is deleted. Your settings stay as they are."),
        )
    })
}

// Input

pub fn devices(s: &AppState) -> Vec<Entry> {
    entries(s, |r: InputDevicesRow| Entry::new(r.id, r.name).value(r.kind.clone()).mark(Mark::Device(r.kind)))
}

pub fn own_shortcuts(_: &AppState) -> Vec<Entry> {
    let entry = |does: &str, keys: &str| Entry::new(keys, does).keys(keys);
    vec![
        entry("Search settings", "/").keys("Ctrl + F"),
        entry("Next page", "Ctrl + J"),
        entry("Previous page", "Ctrl + K"),
        entry("Back", "Alt + Left"),
        entry("Forward", "Alt + Right"),
        entry("Show this page", "Ctrl + /"),
        entry("Keep a change that is asked about", "Ctrl + Enter"),
        entry("Take back the last change", "Ctrl + Z"),
        entry("Make it again", "Ctrl + Shift + Z"),
        entry("Type a value on a slider", "Enter"),
        entry("Close, or clear the search", "Esc"),
    ]
}

/// What is printed on a key, or drawn there, for a name of Linux's.
fn key_name(key: &str) -> &str {
    match key {
        "AudioRaiseVolume" => "Volume up",
        "AudioLowerVolume" => "Volume down",
        "AudioMute" => "Mute",
        "AudioMicMute" => "Microphone mute",
        "AudioPlay" => "Play",
        "AudioPause" => "Pause",
        "AudioNext" => "Next track",
        "AudioPrev" => "Previous track",
        "MonBrightnessUp" => "Brightness up",
        "MonBrightnessDown" => "Brightness down",
        "KbdBrightnessUp" => "Keyboard light up",
        "KbdBrightnessDown" => "Keyboard light down",
        "KbdLightOnOff" => "Keyboard light",
        "PowerOff" => "Power",
        "Alt_L" => "Left Alt",
        "Alt_R" => "Right Alt",
        "Control_L" => "Left Ctrl",
        "Control_R" => "Right Ctrl",
        "Shift_L" => "Left Shift",
        "Shift_R" => "Right Shift",
        "Super_L" => "Left Super",
        "Super_R" => "Right Super",
        other => other,
    }
}

pub fn shortcuts(s: &AppState) -> Vec<Entry> {
    entries(s, |r: KeysShortcutsRow| {
        let keys: Vec<_> = r.keys.split(" + ").map(key_name).collect();
        let also = if r.also.is_empty() { String::new() } else { format!("Also: {}", r.also) };
        Entry::new(r.id, r.does).detail(also).keys(keys.join(" + "))
    })
}

// Device

pub fn graphics(s: &AppState) -> Vec<Entry> {
    entries(s, |r: HardwareGraphicsRow| {
        Entry::new(r.address, r.name).value(r.memory.map(|m| format!("{} memory", bytes(m))).unwrap_or_default())
    })
}

pub fn graphics_drivers(s: &AppState) -> Vec<Entry> {
    entries(s, |r: HardwareGraphicsRow| {
        let none = r.driver.is_empty();
        Entry::new(r.address, r.name).value(if none { "No driver".to_string() } else { r.driver }).alert(none)
    })
}

pub fn memory(s: &AppState) -> Vec<Entry> {
    entries(s, |r: HardwareMemoryRow| {
        Entry::new(r.slot.clone(), r.slot).detail(joined(&[&r.maker, &r.kind, &r.speed])).value(bytes(r.size))
    })
}

pub fn firmware(s: &AppState) -> Vec<Entry> {
    entries(s, |r: DriversFirmwareRow| {
        let value = if r.available.is_empty() { r.version } else { format!("{} → {}", r.version, r.available) };
        Entry::new(r.id, r.name).version(value)
    })
}

/// What is kept in the place where a file system is mounted, or the name of its folder, which for a
/// stick is the stick's own.
fn volume(path: &str) -> String {
    match path {
        "/" => "System".into(),
        "/home" => "Home folders".into(),
        "/boot" | "/efi" | "/boot/efi" => "Startup files".into(),
        _ => path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(path).into(),
    }
}

pub fn mounts(s: &AppState) -> Vec<Entry> {
    entries(s, |r: DisksMountedRow| {
        let share = if r.size > 0.0 { r.used / r.size } else { 0.0 };
        let mut entry = Entry::new(r.path.clone(), volume(&r.path)).detail(joined(&[&r.path, &r.device, &r.kind]));
        entry.level = Some(share);
        entry.value(format!("{} of {} free", bytes(r.free), bytes(r.size))).alert(share > 0.95)
    })
}

pub fn drives(s: &AppState) -> Vec<Entry> {
    entries(s, |r: DisksDrivesRow| {
        let temperature = r.temperature.map(|v| Unit::Celsius.format(v)).unwrap_or_default();
        let worn = r.worn.map(|v| format!("{} worn", Unit::Percent.format(v))).unwrap_or_default();
        let hours = r.hours.map(|v| format!("{} of use", span(v * 3600.0))).unwrap_or_default();
        // An NVMe drive also says why.
        let (health, why) = r.health.split_once(": ").unwrap_or((&r.health, ""));
        let detail = joined(&[&super::capital(why), &r.kind, &bytes(r.size), &temperature, &worn, &hours]);
        let alert = matches!(health, "Failing" | "Too hot");
        let health = if health == "It doesn't say" { "Health unknown" } else { health };
        let entry = Entry::new(r.device.clone(), joined(&[&r.model, &r.device])).detail(detail);
        let entry = entry.value(health).alert(alert).mark(Mark::Device(r.kind.clone()));
        if r.ejects != Some(true) {
            return entry;
        }
        entry.button(Button::run("Eject", Call::new(Action::DisksEject).with("device", r.device)))
    })
}

pub fn wifi(s: &AppState) -> Vec<Entry> {
    entries(s, |r: NetworkWifiNetworksRow| {
        let strength = Strength::of(r.signal);
        let entry = Entry::new(r.name.clone(), r.name.clone())
            .mark(Mark::Wifi(strength))
            .detail(joined(&[strength.word(), if r.secure { "Secured" } else { "Open to anyone" }]));
        let entry = if r.connected {
            entry.value("Connected").button(Button::run("Leave", Call::new(Action::NetworkWifiLeave)))
        } else {
            let join = Button::run("Join", Call::new(Action::NetworkWifiJoin).with("name", r.name.clone()));
            entry.button(if r.secure && !r.saved {
                join.field(Field::new("password", "Password").secret())
            } else {
                join
            })
        };
        if !r.saved {
            return entry;
        }
        let forget = Button::run("Forget", Call::new(Action::NetworkWifiForget).with("name", r.name));
        entry.button(forget.confirm("You will need its password to join again."))
    })
}

pub fn interfaces(s: &AppState) -> Vec<Entry> {
    let mut all = s.metrics.table::<NetworkInterfacesRow>();
    // The inner ends of containers, and VPNs that are off, which have a switch of their own.
    all.retain(|r| r.state != "unmanaged" || !r.address.is_empty());
    // What containers use comes after what this machine is connected with.
    all.sort_by_key(|r| r.kind == "Bridge");
    let entry = |r: NetworkInterfacesRow| {
        let docker = r.kind == "Bridge" && (r.name.starts_with("docker") || r.name.starts_with("br-"));
        let title = joined(&[if docker { "Docker network" } else { &r.kind }, &r.name]);
        let value = match (r.state.as_str(), r.kind.as_str()) {
            _ if !r.address.is_empty() => r.address,
            ("unavailable", "Ethernet") => "No cable".into(),
            ("unavailable", "Wi-Fi") => "Off".into(),
            ("disconnected", _) => "Not connected".into(),
            (state, _) => super::titled(state),
        };
        let connection = if r.connection == r.name { "" } else { &r.connection };
        Entry::new(r.name.clone(), title).detail(joined(&[connection, &r.hardware])).value(value)
    };
    all.into_iter().map(entry).collect()
}

pub fn vpns(s: &AppState) -> Vec<Entry> {
    entries(s, |r: NetworkVpnsRow| {
        let flip = Call::new(Action::NetworkVpn).with("id", r.id.clone()).with("on", !r.on);
        let kind = if r.kind == r.name { String::new() } else { r.kind };
        Entry::new(r.id, r.name).detail(kind).switch("Connected", r.on, flip)
    })
}

pub fn paired(s: &AppState) -> Vec<Entry> {
    entries(s, |r: BluetoothDevicesRow| {
        let call = |action| Call::new(action).with("address", r.address.clone());
        let battery = r.battery.map(|b| format!("{} battery", Unit::Percent.format(b))).unwrap_or_default();
        let state = if r.connected { "Connected" } else { "Not connected" };
        let (verb, action) = if r.connected {
            ("Disconnect", Action::BluetoothDisconnect)
        } else {
            ("Connect", Action::BluetoothConnect)
        };
        Entry::new(r.address.clone(), r.name.clone())
            .mark(Mark::Device(r.kind))
            .detail(joined(&[state, &battery]))
            .button(Button::run(verb, call(action)))
            .button(
                Button::run("Forget", call(Action::BluetoothForget))
                    .confirm("You will have to pair it again to use it."),
            )
    })
}

pub fn nearby(s: &AppState) -> Vec<Entry> {
    entries(s, |r: BluetoothNearbyRow| {
        let pair = Button::run("Pair", Call::new(Action::BluetoothPair).with("address", r.address.clone()));
        // Few know what a "JBL 3" is, but it may well say it itself.
        let kind = if r.name.to_lowercase().contains(&r.kind.to_lowercase()) { String::new() } else { r.kind.clone() };
        Entry::new(r.address, r.name).detail(kind).mark(Mark::Device(r.kind)).button(pair)
    })
}

// Apps

/// What starts the server that agents talk to.
const MCP: &str = "atmos mcp";

pub fn agents(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AgentsInstalledRow| {
        let entry = Entry::new(r.id.clone(), r.name);
        if !r.can_connect {
            let copy = Button {
                label: "Copy command".into(),
                does: Does::Copy(MCP),
                confirm: None,
                title: None,
                fields: Vec::new(),
                asks: None,
                danger: false,
            };
            let entry = entry.detail(format!("Add {MCP} to its MCP servers yourself."));
            return Entry { code: MCP, ..entry }.button(copy);
        }
        let flip = Call::new(Action::AgentsConnect).with("id", r.id).with("on", !r.connected);
        entry.switch("Connected", r.connected, flip)
    })
}

pub fn startup(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AppsStartupRow| {
        let flip = Call::new(Action::AppsSetStartup).with("id", r.id.clone()).with("on", !r.on);
        Entry::new(r.id, r.name).detail(r.command).mark(Mark::App(r.icon)).switch("Starts at login", r.on, flip)
    })
}

pub fn apps(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AppsInstalledRow| {
        let call = |action| Call::new(action).with("id", r.id.clone());
        let entry = Entry::new(r.id.clone(), r.name.clone()).detail(r.comment.clone()).mark(Mark::App(r.icon.clone()));
        let entry = if r.at_login {
            entry
        } else {
            entry.button(Button::run("Start at login", call(Action::AppsSetStartup).with("on", true)))
        };
        entry.button(Button::run("Open", call(Action::AppsOpen)))
    })
}

/// A package's version without its epoch: `7.3.10-4` for `1:7.3.10-4`.
fn tail(version: &str) -> &str {
    version.split_once(':').map_or(version, |(_, tail)| tail)
}

/// The version that a program's makers gave it: `7.3.10` for `1:7.3.10-4`. The rest is Arch's
/// count of how often it was packaged.
fn version(version: &str) -> &str {
    let all = tail(version);
    all.rsplit_once('-').map_or(all, |(own, _)| own)
}

pub fn updates(s: &AppState) -> Vec<Entry> {
    entries(s, |r: SoftwareUpdatesRow| {
        let (old, new) = (version(&r.version), version(&r.available));
        // Only packaged anew: then what tells them apart is what was left out.
        let same = old == new;
        let (old, new) = if same { (tail(&r.version), tail(&r.available)) } else { (old, new) };
        Entry::new(r.name.clone(), r.name.clone()).version(match old == new {
            true => format!("{} → {}", r.version, r.available),
            false => format!("{old} → {new}"),
        })
    })
}

pub fn packages(s: &AppState) -> Vec<Entry> {
    entries(s, |r: SoftwarePackagesRow| {
        // Nothing takes no room: then it isn't known.
        let size = if r.size > 0.0 { bytes(r.size) } else { String::new() };
        let remove = Button::run("Remove", Call::new(Action::SoftwareRemove).with("name", r.name.clone()));
        Entry::new(r.name.clone(), r.name)
            .detail(r.about)
            .version(version(&r.version))
            .amount(size)
            .weight(r.size)
            .button(remove.confirm("It is removed in a window of its own, which asks for your password."))
    })
}

/// When Omarchy runs the scripts of an event.
fn happens(event: &str) -> String {
    match event {
        "battery-low" => "When the battery is low".into(),
        "font-set" => "When the font changes".into(),
        "post-boot" => "When the desktop starts".into(),
        "post-update" => "After an update of Omarchy".into(),
        "pre-refresh-pacman" => "When the package sources are reset".into(),
        "theme-set" => "When the theme changes".into(),
        // Other programs have events of their own.
        other => format!("When “{other}” happens"),
    }
}

/// What to call a hook, by the name of its file.
fn hook_title(file: &str) -> String {
    let name = [".hook", ".sh"].iter().find_map(|end| file.strip_suffix(end)).unwrap_or(file);
    // A number at the start is only for their order.
    let name = match name.split_once('-') {
        Some((order, rest)) if !rest.is_empty() && order.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => name,
    };
    super::titled(name)
}

pub fn hooks(s: &AppState) -> Vec<Entry> {
    let all = s.metrics.table::<HooksScriptsRow>();
    entries(s, |r: HooksScriptsRow| {
        let call = |action| Call::new(action).with("path", r.path.clone());
        // It stays the same row when it is switched, though its file gets another name. Somebody may
        // have both files.
        let twice = all.iter().filter(|other| bare(&other.path) == bare(&r.path)).count() > 1;
        let key = if twice { &r.path } else { bare(&r.path) };
        Entry::new(key, hook_title(&r.name))
            .detail(happens(&r.event))
            .switch("Runs", r.on, call(Action::HooksSet).with("on", !r.on))
            .button(Button::run("Edit", call(Action::HooksEdit)))
    })
}

pub fn variables(s: &AppState) -> Vec<Entry> {
    let mut all = s.metrics.table::<EnvironmentVariablesRow>();
    all.sort_by_key(|r| !r.mine);
    let entry = |r: EnvironmentVariablesRow| {
        let call = |action| Call::new(action).with("name", r.name.clone());
        let entry = Entry::new(r.name.clone(), r.name.clone()).detail(r.value.clone());
        if !r.mine {
            return entry;
        }
        let change = Button::run("Change", call(Action::EnvironmentSet).with("value", r.value));
        entry.button(change.field(Field::new("value", "Value"))).button(
            Button::run("Remove", call(Action::EnvironmentRemove))
                .confirm("Programs opened from now on won't have it."),
        )
    };
    all.into_iter().map(entry).collect()
}

// Admin

/// The name of a service without what systemd adds to it: `app-print\x2dapplet@autostart.service`
/// is `print-applet`.
fn service_title(name: &str) -> String {
    let name = name.trim_end_matches(".service");
    let name = name.strip_suffix("@autostart").map_or(name, |app| app.strip_prefix("app-").unwrap_or(app));
    let mut parts = name.split("\\x");
    let mut title = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let code = part.get(..2).and_then(|hex| u8::from_str_radix(hex, 16).ok()).filter(u8::is_ascii_graphic);
        match code {
            Some(code) => title.extend([char::from(code)].into_iter().chain(part[2..].chars())),
            None => title.extend(["\\x", part]),
        }
    }
    title
}

/// What a service is doing, for which systemd has words of its own.
fn doing(state: &str) -> String {
    match state {
        "dead" => "Not running".into(),
        // It had one thing to do, and did it.
        "exited" => "Finished".into(),
        "auto-restart" => "Restarting".into(),
        start if start.starts_with("start") => "Starting".into(),
        stop if stop.starts_with("stop") => "Stopping".into(),
        other => super::titled(other),
    }
}

/// What can be done to a service.
const SERVED: &[Action] = &[
    Action::ServicesStart,
    Action::ServicesStop,
    Action::ServicesRestart,
    Action::ServicesEnable,
    Action::ServicesDisable,
    Action::ServicesLog,
];

fn service(user: bool, r: ServicesSystemRow) -> Entry {
    let ServicesSystemRow { name, about, state, running, failed, at_start, can_enable } = r;
    let call = |action| Call::new(action).with("name", name.clone()).with("user", user);
    let title = service_title(&name);
    // Some describe themselves with their name.
    let about =
        if about.trim_end_matches(".service") == name.trim_end_matches(".service") { String::new() } else { about };
    let mut entry = Entry::new(name.clone(), title.clone()).detail(about).value(doing(&state)).alert(failed);
    // Atmos doesn't stop what it depends on.
    if user && name == "atmosd.service" {
        return entry;
    }
    entry.tells = Some((call(Action::ServicesStart), SERVED));
    // It ends each time it is started, so there is only an end to that.
    let looping = state == "auto-restart";
    let stop = || {
        let stop = Button::run("Stop", call(Action::ServicesStop));
        stop.confirm(format!("What needs {title} stops working until it runs again."))
    };
    if failed || looping {
        entry = entry.button(Button::run("Log", call(Action::ServicesLog)));
    }
    let entry = match () {
        () if looping => entry.button(stop()),
        () if running => entry.button(Button::run("Restart", call(Action::ServicesRestart))).button(stop()),
        () => entry.button(Button::run("Start", call(Action::ServicesStart))),
    };
    if !can_enable {
        return entry;
    }
    entry.switch(
        "Starts by itself",
        at_start,
        call(if at_start { Action::ServicesDisable } else { Action::ServicesEnable }),
    )
}

pub fn user_services(s: &AppState) -> Vec<Entry> {
    entries(s, |r: ServicesUserRow| {
        // The two tables have the same columns.
        let ServicesUserRow { name, about, state, running, failed, at_start, can_enable } = r;
        service(true, ServicesSystemRow { name, about, state, running, failed, at_start, can_enable })
    })
}

pub fn system_services(s: &AppState) -> Vec<Entry> {
    entries(s, |r: ServicesSystemRow| service(false, r))
}

/// What a value is called where it is chosen.
pub fn named(s: &AppState, metric: Metric, value: &Value) -> String {
    match value {
        Value::Text(text) if metric.kind() == Kind::Choice => option_name(s, metric, text),
        _ => write(metric, value),
    }
}

/// What an option in the log was called. What a menu offers is known only once its page was open.
fn option_name(s: &AppState, metric: Metric, value: &str) -> String {
    if let Some(option) = s.metrics.get(metric).options.iter().find(|option| option.value == value) {
        return option.label.clone();
    }
    let words = |slug: &str| {
        let words = slug.split(['-', '_', ' ']).filter(|word| !word.is_empty());
        words.map(super::capital).collect::<Vec<_>>().join(" ")
    };
    match metric {
        Metric::AppearanceWallpaper => {
            let stem = std::path::Path::new(value).file_stem().map_or(value.into(), |stem| stem.to_string_lossy());
            // Themes number theirs, for the order.
            let name = stem.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['-', '_']);
            words(if name.is_empty() { &stem } else { name })
        }
        Metric::AppearanceTheme
        | Metric::DefaultsBrowser
        | Metric::DefaultsTerminal
        | Metric::DefaultsEditor
        | Metric::DefaultsAgent => words(value),
        _ => write(metric, &Value::Text(value.into())),
    }
}

/// What the log says about a display: `Dell U2720Q: 1.5× → 2×`.
struct OfDisplay<'a> {
    display: &'a str,
    was: &'a str,
    now: &'a str,
}

impl OfDisplay<'_> {
    fn read(text: &str) -> Option<OfDisplay<'_>> {
        let (display, change) = text.rsplit_once(": ")?;
        let (was, now) = change.split_once(" → ")?;
        Some(OfDisplay { display, was, now })
    }

    /// What makes it as it was, if that display is still there and can be so.
    fn back(&self, s: &AppState, action: Action) -> Option<Call> {
        let all = s.metrics.table::<DisplaysConnectedRow>();
        if action == Action::DisplaysArrange {
            return arrange::is(self.was, &all).map(|_| arrange::again(self.was));
        }
        let display = all.iter().find(|d| d.on && display_name(d, &all) == self.display)?;
        let offered = || display.scales.split(' ').any(|scale| Some(scale) == self.was.strip_suffix('×'));
        self.call(display, action).filter(|_| action != Action::DisplaysSetScale || offered())
    }

    fn call(&self, display: &DisplaysConnectedRow, action: Action) -> Option<Call> {
        let call = Call::new(action).with("display", display.name.clone());
        let bare = |unit: char| self.was.strip_suffix(unit);
        Some(match action {
            Action::DisplaysSetBrightness => call.with("brightness", bare('%')?.parse::<f64>().ok()?),
            Action::DisplaysSetScale => call.with("scale", bare('×')?),
            Action::DisplaysSetRotation => call.with("rotation", bare('°')?),
            Action::DisplaysSetMode => {
                call.with("mode", display.modes.split(' ').find(|mode| mode_name(mode) == self.was)?)
            }
            _ => return None,
        })
    }
}

/// What the log says about something that is on or off: `Firefox: Off`.
struct Switched<'a> {
    action: Action,
    /// The name of an agent or a program, or the file of a hook.
    what: &'a str,
    on: bool,
}

impl Switched<'_> {
    fn read<'a>(name: &str, text: &'a str) -> Option<Switched<'a>> {
        let action = Action::from_name(name)?;
        let (what, state) = text.rsplit_once(": ")?;
        let on = match state {
            "On" => true,
            "Off" => false,
            _ => return None,
        };
        // The file of a hook that is off has another name.
        let what = if action == Action::HooksSet { bare(what) } else { what };
        matches!(action, Action::AgentsConnect | Action::AppsSetStartup | Action::HooksSet).then_some(Switched {
            action,
            what,
            on,
        })
    }

    /// What was done, for its title.
    fn done(&self) -> &'static str {
        match (self.action, self.on) {
            (Action::AgentsConnect, true) => "Connected",
            (Action::AgentsConnect, false) => "Disconnected",
            (Action::AppsSetStartup, true) => "Starts at login",
            (Action::AppsSetStartup, false) => "No longer starts at login",
            (_, true) => "Switched on",
            (_, false) => "Switched off",
        }
    }

    fn title(&self) -> String {
        match self.action {
            Action::HooksSet => hook_title(self.what.rsplit('/').next().unwrap_or(self.what)),
            _ => self.what.into(),
        }
    }

    /// What switches it back, if it still is as it was switched, and it is clear which one it was.
    fn back(&self, s: &AppState) -> Option<Call> {
        let to = !self.on;
        let one = |found: Vec<(String, bool)>| match &found[..] {
            [(id, on)] if *on == self.on => Some(id.clone()),
            _ => None,
        };
        let (name, id) = match self.action {
            Action::AgentsConnect => {
                let all = s.metrics.table::<AgentsInstalledRow>().into_iter();
                ("id", one(all.filter(|r| r.name == self.what && r.can_connect).map(|r| (r.id, r.connected)).collect()))
            }
            Action::AppsSetStartup => {
                let all = s.metrics.table::<AppsStartupRow>().into_iter();
                let found: Vec<_> = all.filter(|r| r.name == self.what).map(|r| (r.id, r.on)).collect();
                if !found.is_empty() {
                    ("id", one(found))
                } else {
                    // One that only Atmos has made start isn't listed there any more.
                    let all = s.metrics.table::<AppsInstalledRow>().into_iter();
                    ("id", one(all.filter(|r| r.name == self.what).map(|r| (r.id, r.at_login)).collect()))
                }
            }
            _ => {
                let all = s.metrics.table::<HooksScriptsRow>().into_iter();
                ("path", one(all.filter(|r| bare(&r.path) == self.what).map(|r| (r.path, r.on)).collect()))
            }
        };
        Some(Call::new(self.action).with(name, id?).with("on", to))
    }
}

/// The file of a hook as it is when it is on.
fn bare(path: &str) -> &str {
    path.strip_suffix(".sample").unwrap_or(path)
}

/// What can be changed of a single display, in the order to set it back: which scales there are
/// depends on the resolution.
const OF_DISPLAYS: [(Action, &str); 4] = [
    (Action::DisplaysSetMode, "resolution"),
    (Action::DisplaysSetRotation, "rotation"),
    (Action::DisplaysSetScale, "scale"),
    (Action::DisplaysSetBrightness, "brightness"),
];

/// A setting of one display that was changed, in the words of the log.
#[derive(serde::Deserialize)]
pub struct DisplayChanged {
    name: String,
    #[serde(rename = "of")]
    display: String,
    was: String,
    now: String,
}

/// What sets displays back that still are as they were made, and what to say of it. Then what to say
/// of those that can't be reached.
pub fn displays_back(
    changed: &[DisplayChanged],
    all: &[DisplaysConnectedRow],
    light: &[DisplaysLightRow],
) -> (Vec<(String, Call)>, Vec<String>) {
    let (mut backs, mut gone) = (Vec::new(), Vec::new());
    for (action, what) in OF_DISPLAYS {
        for c in changed.iter().filter(|c| c.name == action.name() && c.was != c.now) {
            let title = &c.display;
            let Some(display) = all.iter().find(|d| d.on && display_name(d, all) == *title) else {
                gone.push(format!("{title} is not connected, so its {what} can't be set back to {}.", c.was));
                continue;
            };
            let percent = |text: &str| text.strip_suffix('%').and_then(|v| v.parse::<f64>().ok());
            let (now, same) = match action {
                Action::DisplaysSetMode => (mode_name(&display.mode), false),
                Action::DisplaysSetRotation => (format!("{}°", display.rotation), false),
                Action::DisplaysSetScale => (format!("{}×", display.scale), false),
                _ => {
                    let Some(v) = light.iter().find(|l| l.name == display.name).map(|l| l.brightness) else { continue };
                    // A display may round what it is given.
                    let near = |text: &str| percent(text).is_some_and(|there| (there - v).abs() <= 2.0);
                    (format!("{v}%"), near(&c.now) && !near(&c.was))
                }
            };
            if !same && now != c.now {
                continue;
            }
            let change = OfDisplay { display: title, was: &c.was, now: &c.now };
            if let Some(call) = change.call(display, action) {
                backs.push((format!("set the {what} of {title} back from {now} to {}", c.was), call));
            }
        }
    }
    // Last, as they have to fit together.
    for c in changed.iter().filter(|c| c.name == Action::DisplaysArrange.name() && c.was != c.now) {
        match arrange::is(&c.now, all) {
            Some(true) => {
                let how = arrange::told(&c.was, all).unwrap_or_default();
                backs.push((format!("arrange the displays as before: {how}"), arrange::again(&c.was)));
            }
            Some(false) => {}
            None => gone.push("The displays are not the same ones, so they can't be arranged as before.".into()),
        }
    }
    (backs, gone)
}

/// One change for the many of a slider that is moved step by step, from the first value to the last.
fn at_once(rows: Vec<AtmosChangesRow>) -> Vec<AtmosChangesRow> {
    /// How far apart two steps may be, in milliseconds.
    const PAUSE: f64 = 60_000.0;
    let mut out: Vec<AtmosChangesRow> = Vec::new();
    let mut reached = f64::MAX;
    for row in rows {
        // The latest is first.
        let light = Action::DisplaysSetBrightness.name();
        let same = out.last().filter(|later| later.name == light && row.name == light && reached - row.at < PAUSE);
        if let Some((later, earlier)) =
            same.and_then(|later| OfDisplay::read(&later.now).zip(OfDisplay::read(&row.now)))
            && later.display == earlier.display
            && earlier.was != later.now
        {
            let all = format!("{}: {} → {}", later.display, earlier.was, later.now);
            reached = row.at;
            out.last_mut().expect("it is the last").now = all;
            continue;
        }
        let follows = out.last_mut().filter(|later| {
            Metric::from_name(&row.name).is_some_and(|m| m.kind() == Kind::Level)
                && (later.name == row.name && later.was.as_ref() == Some(&row.now))
                && (row.was.is_some() && row.was.as_ref() != Some(&later.now))
                && reached - row.at < PAUSE
        });
        reached = row.at;
        match follows {
            Some(later) => later.was = row.was,
            None => out.push(row),
        }
    }
    out
}

pub fn changes(s: &AppState) -> Vec<Entry> {
    let rows = at_once(s.metrics.table());
    // What each setting was changed to last. The latest is first.
    let mut last: BTreeMap<String, String> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.was.is_some()) {
        last.entry(row.name.clone()).or_insert_with(|| row.now.clone());
    }
    // The same for each display. What was on trial and taken back is as it was before that.
    let mut shown: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    for row in &rows {
        if let Some((display, "taken back")) = row.now.rsplit_once(": ") {
            shown.entry((row.name.clone(), display.into())).or_insert(None);
        } else if let Some(change) = OfDisplay::read(&row.now) {
            let last = shown.entry((row.name.clone(), change.display.into()));
            last.or_insert_with(|| Some(change.now.into())).get_or_insert_with(|| change.was.into());
        }
    }
    // And of what is on or off.
    let mut states: BTreeMap<(String, String), bool> = BTreeMap::new();
    for row in &rows {
        if let Some(change) = Switched::read(&row.name, &row.now) {
            states.entry((row.name.clone(), change.what.into())).or_insert(change.on);
        }
    }
    let entry = |r: AtmosChangesRow| {
        let metric = Metric::from_name(&r.name);
        let switched = Switched::read(&r.name, &r.now);
        let undone = |c: &Switched| states.get(&(r.name.clone(), c.what.into())) != Some(&c.on);
        let flipped = switched.as_ref().is_some_and(undone);
        let of_display = Action::from_name(&r.name).zip(OfDisplay::read(&r.now));
        let as_before = of_display.as_ref().is_some_and(|(_, change)| {
            shown.get(&(r.name.clone(), change.display.into())).and_then(Option::as_deref) == Some(change.was)
        });
        let back = of_display.filter(|_| !as_before).and_then(|(action, change)| change.back(s, action));
        let back = back.or_else(|| switched.as_ref().filter(|_| !flipped)?.back(s));
        let title = match (&switched, Action::from_name(&r.name).and_then(super::deed)) {
            (Some(change), Some((hub, _))) => format!("{}: {}", hub.label(), change.done()),
            _ => setting(&r.name),
        };
        let show = |text: &str| match metric.and_then(|m| Some((m, logged(m, text)?))) {
            Some((metric, value)) => named(s, metric, &value),
            None if switched.is_some() => switched.as_ref().map(Switched::title).unwrap_or_default(),
            None if r.name.starts_with("services.") => service_title(text),
            None if r.name == Action::DisplaysArrange.name() => {
                let told = arrange::told_change(text, &s.metrics.table::<DisplaysConnectedRow>());
                told.unwrap_or_else(|| sentence(text.strip_prefix("Displays: ").unwrap_or(text)))
            }
            None => text.to_string(),
        };
        let was = r.was.as_deref();
        let detail = was.map_or_else(|| show(&r.now), |was| format!("{} → {}", show(was), show(&r.now)));
        // By its button here or in any other way. There is nothing more to take back then.
        let undone = as_before || flipped || was.is_some() && was == last.get(&r.name).map(String::as_str);
        let detail = if undone { joined(&[&detail, "taken back"]) } else { detail };
        let deed = || Action::from_name(&r.name).and_then(super::deed).map(|(hub, _)| Found::page(hub));
        let home = metric.and_then(super::home_of).or_else(deed);
        let page = home.as_ref().map_or(Hub::Changes, |home| home.hub);
        let entry = Entry::new(r.id, title).detail(detail).value(Unit::Moment.format(r.at)).mark(Mark::Page(page));
        let entry = Entry { leads: home.map(|home| (home, String::new())), exact: r.when.unwrap_or_default(), ..entry };
        if let Some(call) = back {
            return entry.button(Button::run("Take back", call));
        }
        match metric.filter(|m| m.writable() && !undone).and_then(|m| Some((m, logged(m, was?)?))) {
            Some((metric, value)) => entry.button(Button {
                label: "Take back".into(),
                does: Does::Set(metric, value),
                confirm: None,
                title: None,
                fields: Vec::new(),
                asks: None,
                danger: false,
            }),
            None => entry,
        }
    };
    rows.into_iter().map(entry).collect()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use serde_json::json;

    use super::super::tests::check;
    use super::super::{Item, of};
    use super::*;

    #[test]
    fn what_was_taken_back_says_so() {
        let mut s = AppState::default();
        let row = |id: &str, name: &str, was: Option<&str>, now: &str| json!({"id": id, "name": name, "was": was, "now": now, "at": 1e12 + 1e8 * id.parse::<f64>().unwrap()});
        let rows = [
            row("5", "windows.gaps_in", Some("8"), "5"),
            row("4", "windows.gaps_in", Some("5"), "8"),
            row("3", "windows.blur", Some("true"), "false"),
            row("2", "windows.gaps_in", Some("3"), "5"),
            row("1", "services.stop", None, "sshd.service"),
        ];
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        let all: Vec<_> = changes(&s).into_iter().map(|e| (e.detail, e.buttons.len())).collect();
        let want =
            [("8 px → 5 px", 1), ("5 px → 8 px · taken back", 0), ("On → Off", 1), ("3 px → 5 px", 1), ("sshd", 0)];
        assert_eq!(all, want.map(|(detail, buttons)| (detail.to_string(), buttons)));
    }

    #[test]
    fn versions_and_disks_are_told_plainly() {
        let said = ["1:7.3.10-4", "3.35.11-1", "r12.ab-c-2", "5"].map(version);
        assert_eq!(said, ["7.3.10", "3.35.11", "r12.ab-c", "5"]);
        let said = ["/", "/boot", "/mnt/data", "/run/media/user/My stick/"].map(volume);
        assert_eq!(said, ["System", "Startup files", "data", "My stick"]);

        let mut s = AppState::default();
        let row = |name, version, available| json!({"name": name, "version": version, "available": available});
        let rows = [
            row("new", "1:4.6.1-1", "1:4.6.2-1"),
            row("rebuilt", "1:7.3.10-4", "1:7.3.10-5"),
            row("renumbered", "5.0-1", "1:5.0-1"),
        ];
        let table = json!({"state": "ok", "at": 1, "rows": rows});
        s.metrics.put(Metric::SoftwareUpdates, serde_json::from_value(table).unwrap());
        let values: Vec<_> = updates(&s).into_iter().map(|entry| entry.value).collect();
        assert_eq!(values, ["4.6.1 → 4.6.2", "7.3.10-4 → 7.3.10-5", "5.0-1 → 1:5.0-1"]);
    }

    #[test]
    fn services_have_the_names_people_use() {
        for (name, title) in [
            ("sshd.service", "sshd"),
            ("app-print\\x2dapplet@autostart.service", "print-applet"),
            ("app-com.mitchellh.ghostty.service", "app-com.mitchellh.ghostty"),
            ("wayland-wm@hyprland.desktop.service", "wayland-wm@hyprland.desktop"),
            ("odd\\xzz.service", "odd\\xzz"),
            ("odd\\x2", "odd\\x2"),
            ("odd\\xé", "odd\\xé"),
        ] {
            assert_eq!(service_title(name), title);
        }
        let said = ["running", "dead", "not running", "exited", "start-pre", "stop-sigterm", "auto-restart"].map(doing);
        let want = ["Running", "Not running", "Not running", "Finished", "Starting", "Stopping", "Restarting"];
        assert_eq!(said, want);
    }
    use crate::metrics::{Reading, State};

    /// The backend's own made-up machine, so the rows are what atmosd sends.
    pub fn machine() -> AppState {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/internal/metrics/testdata/expected.json");
        let all: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let mut s = AppState::default();
        for (name, reading) in all {
            let mut reading = reading;
            reading["state"] = json!(if reading.get("reason").is_some() { "unavailable" } else { "ok" });
            reading["at"] = json!(1);
            let reading: Reading = serde_json::from_value(reading).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(reading.state != State::Pending);
            s.metrics.put(Metric::from_name(&name).unwrap(), reading);
        }
        s
    }

    /// What stands out is what the sidebar counts. A reading that failed is told as well, in the words
    /// of its page, below what is wrong with the machine.
    #[test]
    fn what_cannot_be_read_is_no_alarm() {
        let why = "the counters did not advance";
        let all = [("cpu.thread.usage", why), ("cpu.usage", why), ("sensors.fans", why), ("disk sda", "it is failing")];
        let rows = all.iter().map(|(name, reason)| json!({"name": name, "reason": reason})).collect();
        let mut s = AppState::default();
        s.metrics.put(Metric::DiagnosticsProblems, Reading { rows, state: State::Ok, ..Reading::default() });
        let told = problems(&s);
        let said: Vec<_> = told.iter().map(|e| (e.title.as_str(), e.detail.as_str(), e.alert)).collect();
        let quiet = "Couldn't be read: the counters did not advance";
        let want = [
            ("Disks: sda", "It is failing", true),
            ("Monitor: Processor threads", quiet, false),
            ("Monitor: Processor", quiet, false),
            ("Monitor: Fans", quiet, false),
        ];
        assert_eq!(said, want);
        assert_eq!(told.iter().filter(|e| e.alert).count(), super::super::troubles(&s));
        assert!(told.iter().all(|e| e.leads.is_some()));
    }

    #[test]
    fn a_problem_is_called_what_its_page_calls_it() {
        let mut s = machine();
        let titles = |s: &AppState| problems(s).into_iter().map(|e| (e.title, e.detail)).collect::<Vec<_>>();
        let said = |title: &str, detail: &str| (title.to_string(), detail.to_string());
        let failed = "This service failed";
        let disks =
            [said("Disks: My stick", "99% full"), said("Disks: sda", "Old is failing. Copy what matters off it soon.")];
        assert_eq!(titles(&s)[..2], disks);
        assert_eq!(titles(&s)[2..], [said("sys-bad", failed), said("usr-bad", failed)]);
        let rows = json!([
            {"name": "Hyprland 1", "reason": "line 3"},
            {"name": "disks.drives", "reason": "no answer"},
            {"name": "idle.lock", "reason": "no answer"},
        ]);
        let rows: Reading = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::DiagnosticsProblems, rows);
        let titles: Vec<_> = titles(&s).into_iter().map(|(title, _)| title).collect();
        assert_eq!(titles, ["Hyprland 1", "Disks: Drives", "Idle: Lock after"]);
    }

    #[test]
    fn a_service_in_trouble_shows_its_log() {
        let buttons = |state: &str, running, failed| {
            let r = ServicesSystemRow {
                name: "a.service".into(),
                about: String::new(),
                state: state.into(),
                running,
                failed,
                at_start: true,
                can_enable: true,
            };
            service(false, r).buttons.into_iter().map(|b| b.label).collect::<Vec<_>>()
        };
        assert_eq!(buttons("failed", false, true), ["Log", "Start"]);
        assert_eq!(buttons("auto-restart", false, false), ["Log", "Stop"]);
        assert_eq!(buttons("running", true, false), ["Restart", "Stop"]);
        assert_eq!(buttons("dead", false, false), ["Start"]);
    }

    #[test]
    fn what_is_chosen_by_its_looks_has_a_name_too() {
        for (metric, name) in [
            (Metric::AppearanceTheme, "Appearance: Theme"),
            (Metric::AppearanceWallpaper, "Appearance: Wallpaper"),
            (Metric::AppearanceAccent, "Appearance: Accent of apps"),
        ] {
            assert_eq!(setting(metric.name()), name);
        }
    }

    #[test]
    fn changes_are_told_in_the_words_of_the_pages() {
        let mut s = AppState::default();
        let row = |id: usize, name: &str, was: &str, now: &str, at: u32| json!({"id": id.to_string(), "name": name, "was": was, "now": now, "at": f64::from(at) * 1000.0});
        let rows = json!([
            // A slider, step by step, and once more after a while.
            row(9, "audio.volume", "50", "55", 1003),
            row(8, "audio.volume", "45", "50", 1002),
            row(7, "audio.volume", "40", "45", 1001),
            row(6, "audio.volume", "10", "40", 500),
            // Not into nothing, and a switch is no slider.
            row(5, "idle.lock", "600", "300", 402),
            row(4, "idle.lock", "300", "600", 401),
            row(3, "windows.blur", "false", "true", 302),
            row(2, "windows.blur", "true", "false", 301),
            row(1, "defaults.browser", "chromium", "brave-origin", 200),
            row(0, "appearance.wallpaper", "/a/1-the-sea.png", "/b/42.jpg", 100),
        ]);
        let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::AtmosChanges, rows);
        let all = changes(&s);
        let said: Vec<_> = all.iter().map(|e| (e.key.as_str(), e.detail.as_str())).collect();
        let want = [
            ("9", "40% → 55%"),
            ("6", "10% → 40%"),
            ("5", "10 min → 5 min"),
            ("4", "5 min → 10 min · taken back"),
            ("3", "Off → On"),
            ("2", "On → Off · taken back"),
            ("1", "Chromium → Brave Origin"),
            ("0", "The Sea → 42"),
        ];
        assert_eq!(said, want);
        assert!(
            matches!(&all[0].buttons[0].does, Does::Set(_, Value::Number(v)) if *v == 40.0),
            "all of it is taken back"
        );
        let page = |i: usize| all[i].mark.clone().unwrap();
        assert_eq!((page(0), page(6)), (Mark::Page(Hub::Sound), Mark::Page(Hub::Defaults)));
    }

    /// What was changed on one of several displays can be taken back, as the settings can.
    #[test]
    fn changes_of_a_display_can_be_taken_back() {
        let mut s = AppState::default();
        let display = |name: &str, title: &str| {
            json!({
                "name": name, "title": title, "on": true, "mode": "3840x2160@60", "modes": "3840x2160@60 1920x1080@60",
                "scale": 2, "scales": "1 1.5 2", "rotation": "0", "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
            })
        };
        let put = |s: &mut AppState, metric, rows: serde_json::Value| {
            s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        };
        put(
            &mut s,
            Metric::DisplaysConnected,
            json!([display("eDP-1", "Built-in"), display("DP-1", "Dell"), display("DP-2", "Dell")]),
        );
        let row = |id: i32, name: &str, now: &str, at: f64| json!({"id": id.to_string(), "name": format!("displays.set_{name}"), "now": now, "at": 1e12 + at * 1000.0});
        put(
            &mut s,
            Metric::AtmosChanges,
            json!([
                // Three steps of one slider, the middle one read a little lower than it was set.
                row(9, "brightness", "Dell (DP-2): 49% → 40%", 903.0),
                row(8, "brightness", "Dell (DP-2): 60% → 50%", 902.0),
                row(7, "brightness", "Built-in: 80% → 70%", 901.0),
                row(6, "scale", "Dell (DP-1): taken back", 800.0),
                row(5, "scale", "Dell (DP-1): 2× → 1.5×", 790.0),
                row(4, "scale", "Dell (DP-1): 1× → 2×", 600.0),
                row(3, "mode", "Built-in: 1920 × 1080 at 60 Hz → 3840 × 2160 at 60 Hz", 500.0),
                row(2, "rotation", "Built-in: 90° → 0°", 400.0),
                row(1, "scale", "Gone: 1× → 2×", 300.0),
            ]),
        );
        let all = changes(&s);
        let said: Vec<_> = all
            .iter()
            .map(|e| {
                let back = e.buttons.first().map(|button| match &button.does {
                    Does::Run(call) => format!(
                        "{} {}",
                        call.action.name(),
                        json!(call.args.iter().cloned().collect::<BTreeMap<_, _>>())
                    ),
                    _ => panic!("{}", e.detail),
                });
                (e.detail.as_str(), back.unwrap_or_default())
            })
            .collect();
        let run = |name: &str, args: serde_json::Value| format!("displays.set_{name} {args}");
        let want = [
            ("Dell (DP-2): 60% → 40%", run("brightness", json!({"display": "DP-2", "brightness": 60.0}))),
            ("Built-in: 80% → 70%", run("brightness", json!({"display": "eDP-1", "brightness": 80.0}))),
            ("Dell (DP-1): taken back", String::new()),
            ("Dell (DP-1): 2× → 1.5× · taken back", String::new()),
            ("Dell (DP-1): 1× → 2×", run("scale", json!({"display": "DP-1", "scale": "1"}))),
            (
                "Built-in: 1920 × 1080 at 60 Hz → 3840 × 2160 at 60 Hz",
                run("mode", json!({"display": "eDP-1", "mode": "1920x1080@60"})),
            ),
            ("Built-in: 90° → 0°", run("rotation", json!({"display": "eDP-1", "rotation": "90"}))),
            // It isn't connected any more.
            ("Gone: 1× → 2×", String::new()),
        ];
        assert_eq!(said, want);
    }

    #[test]
    fn all_that_atmosd_logs_has_a_name() {
        let tried = include_str!("../../backend/internal/metrics/testdata/changes.txt");
        let mut logged = 0;
        for change in tried.split("## ").filter(|change| change.contains("\nlogs: ")) {
            let name = change.split_whitespace().next().unwrap();
            assert!(Action::from_name(name).and_then(crate::pages::deed).is_some(), "{name}");
            logged += 1;
        }
        assert!(logged > 20, "{logged}");

        let mut s = AppState::default();
        let rows = json!([
            {"id": "2", "name": "services.stop", "was": null, "now": "app-print\\x2dapplet@autostart.service", "at": 2},
            {"id": "1", "name": "displays.arrange", "was": null, "now": "", "at": 1},
        ]);
        s.metrics
            .put(Metric::AtmosChanges, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        let all = changes(&s);
        let said: Vec<_> = all.iter().map(|e| (e.title.as_str(), e.detail.as_str(), e.buttons.len())).collect();
        assert_eq!(said, [("Services: Stopped", "print-applet", 0), ("Displays: Arrangement", "", 0)]);
        assert_eq!(all[0].mark, Some(Mark::Page(Hub::Services)));
    }

    #[test]
    fn a_device_nearby_says_what_it_is_once() {
        let mut s = machine();
        let rows = json!([
            {"address": "1", "name": "JBL 3", "kind": "Speaker"},
            {"address": "2", "name": "Somebody's Phone", "kind": "Phone"},
            {"address": "3", "name": "Thing", "kind": ""},
        ]);
        let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
        s.metrics.put(Metric::BluetoothNearby, rows);
        let all = nearby(&s);
        assert_eq!(all.iter().map(|e| e.detail.as_str()).collect::<Vec<_>>(), ["Speaker", "", ""]);
        assert_eq!(all[1].mark, Some(Mark::Device("Phone".into())));
    }

    /// Or a list would move as it is read.
    #[test]
    fn whether_a_list_has_marks_is_known_before_it_is_read() {
        let s = machine();
        for list in Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items) {
            let Item::List(list) = list else { continue };
            for entry in list.entries(&s).iter() {
                assert_eq!(entry.mark.is_some(), list.table().is_some_and(crate::pages::marked), "{}", entry.key);
            }
        }
    }

    #[test]
    fn a_failing_drive_stands_out() {
        let mut s = machine();
        let mut drive = |health: &str| {
            let rows =
                json!([{"device": "nvme0n1", "model": "Fast One", "size": 2000, "kind": "NVMe SSD", "health": health}]);
            let rows = serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap();
            s.metrics.put(Metric::DisksDrives, rows);
            let e = drives(&s).remove(0);
            (e.value, e.detail.split(" · ").next().unwrap().to_string(), e.alert)
        };
        let said = |value: &str, detail: &str, alert| (value.to_string(), detail.to_string(), alert);
        assert_eq!(drive("Good"), said("Good", "NVMe SSD", false));
        assert_eq!(drive("It doesn't say"), said("Health unknown", "NVMe SSD", false));
        assert_eq!(drive("Too hot"), said("Too hot", "NVMe SSD", true));
        assert_eq!(drive("Failing"), said("Failing", "NVMe SSD", true));
        let why = "Its spare space is used up";
        assert_eq!(drive("Failing: its spare space is used up"), said("Failing", why, true));
    }

    #[test]
    fn a_shortcut_is_found_by_its_keys() {
        let all = own_shortcuts(&AppState::default());
        let found: Vec<_> = all.iter().filter(|e| e.matches("ctrl j")).map(|e| e.title.as_str()).collect();
        assert_eq!(found, ["Next page"]);
        // As shortcuts are mostly typed.
        for typed in ["ctrl+j", "ctrl + j"] {
            assert!(all.iter().filter(|e| e.matches(typed)).map(|e| &e.title).eq(["Next page"]), "{typed}");
        }
    }

    #[test]
    fn a_long_list_is_made_once_for_each_reading() {
        let mut s = machine();
        let items = Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items);
        let lists = items.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        let long: Vec<_> = lists.filter(|list| list.long).collect();
        assert!(!long.is_empty());
        for list in long {
            let table = list.table().unwrap();
            let all = list.entries(&s);
            assert!(!all.is_empty() && Rc::ptr_eq(&all, &list.entries(&s)), "{table:?}");
            // So is the text that they are searched by.
            assert!(all.iter().all(|e| e.matches(&e.title.to_lowercase())));
            assert!(list.entries(&s).iter().all(|e| e.sought.get().is_some()), "{table:?}");

            // All that its rows say is in its table.
            let mut alone = AppState::default();
            alone.metrics.put(table, s.metrics.get(table).clone());
            let said = |all: &[Entry]| {
                let said = all.iter().map(|e| (e.name(), e.detail.clone(), e.value.clone(), e.work_keys().collect()));
                said.collect::<Vec<(_, _, _, Vec<_>)>>()
            };
            assert_eq!(said(&all), said(&list.entries(&alone)), "{table:?}");

            let mut next = s.metrics.get(table).clone();
            next.rows.pop();
            s.metrics.put(table, next);
            assert_eq!(list.entries(&s).len(), all.len() - 1, "{table:?}");
        }
    }

    #[test]
    fn every_row_can_do_what_it_offers() {
        let mut s = machine();
        let changes = json!([
            {"id": "2", "at": 1.0, "name": "audio.volume", "was": "30", "now": "40"},
            {"id": "1", "at": 1.0, "name": "bluetooth.pair", "now": "00"},
        ]);
        s.metrics.put(
            Metric::AtmosChanges,
            Reading { rows: changes.as_array().unwrap().clone(), state: State::Ok, ..Reading::default() },
        );
        for &hub in Hub::ALL {
            for item in of(hub).iter().flat_map(|section| section.items) {
                let Item::List(list) = item else { continue };
                let rows = (list.rows)(&s);
                let name = list.table().map_or("this window", Metric::name);
                let read = list
                    .table()
                    .is_none_or(|t| !(s.metrics.get(t).rows.is_empty() && s.metrics.get(t).values.is_empty()));
                assert_eq!(!rows.is_empty(), read, "{name}");
                let mut keys = std::collections::BTreeSet::new();
                for row in rows {
                    assert!(keys.insert(row.key.clone()), "{name} has {} twice", row.key);
                    assert!(!row.title.is_empty(), "{name}: {} has no title", row.key);
                    for button in &row.buttons {
                        check(button, name);
                    }
                    let calls = row.switch.iter().map(|(label, _, call)| (*label, call.clone()));
                    let picked =
                        row.picks.iter().flat_map(|p| p.options.iter().map(|o| (p.label, (p.choose)(&o.value))));
                    for (label, call) in calls.chain(picked) {
                        check(&Button::run(label, call), name);
                    }
                    for pick in &row.picks {
                        assert!(pick.options.iter().any(|o| o.value == pick.now), "{name}: {} isn't offered", pick.now);
                    }
                }
            }
        }
    }

    #[test]
    fn a_change_can_be_taken_back() {
        let mut s = AppState::default();
        let rows = json!([{"id": "1", "at": 1.0, "name": "audio.muted", "was": "false", "now": "true"}]);
        s.metrics.put(Metric::AtmosChanges, Reading { rows: rows.as_array().unwrap().clone(), ..Reading::default() });
        let row = &changes(&s)[0];
        assert_eq!((row.title.as_str(), row.detail.as_str()), ("Sound: Mute", "Off → On"));
        assert!(matches!(&row.buttons[0].does, Does::Set(Metric::AudioMuted, crate::metrics::Value::Flag(false))));
    }

    /// What single displays go back to, in an order that works, and only if nobody has changed them since.
    #[test]
    fn displays_go_back() {
        let changed = |name: &str, display: &str, was: &str, now: &str| {
            let (display, was, now) = (display.into(), was.into(), now.into());
            DisplayChanged { name: name.into(), display, was, now }
        };
        let display = |name: &str, title: &str| -> DisplaysConnectedRow {
            serde_json::from_value(json!({
                "name": name, "title": title, "on": true, "focused": false, "x": 0, "y": 0, "width": 1920,
                "height": 1080, "mode": "1920x1080@60", "modes": "3840x2160@60 1920x1080@60", "scale": 2,
                "scales": "1 2", "rotation": "90",
            }))
            .unwrap()
        };
        let all = [display("eDP-1", "Built-in display"), display("DP-1", "Dell"), display("DP-2", "Dell")];
        let light =
            [("eDP-1", 41.0), ("DP-1", 80.0)].map(|(name, v)| DisplaysLightRow { name: name.into(), brightness: v });
        let (backs, gone) = displays_back(
            &[
                changed("displays.set_brightness", "Built-in display", "62%", "40%"),
                changed("displays.set_brightness", "Dell (DP-1)", "62%", "40%"),
                // Only the larger resolution offers it.
                changed("displays.set_scale", "Dell (DP-2)", "1.5×", "2×"),
                changed("displays.set_mode", "Dell (DP-2)", "3840 × 2160 at 60 Hz", "1920 × 1080 at 60 Hz"),
                changed("displays.set_rotation", "Dell (DP-1)", "90°", "90°"),
                changed("displays.set_rotation", "Built-in display", "0°", "180°"),
                changed("displays.set_scale", "Eizo", "1×", "2×"),
                changed("services.start", "Dell (DP-1)", "a", "b"),
            ],
            &all,
            &light,
        );
        let said: Vec<_> = backs.iter().map(|(what, call)| format!("{what} | {}", call.request()["value"])).collect();
        assert_eq!(
            said,
            [
                r#"set the resolution of Dell (DP-2) back from 1920 × 1080 at 60 Hz to 3840 × 2160 at 60 Hz | {"display":"DP-2","mode":"3840x2160@60"}"#,
                r#"set the scale of Dell (DP-2) back from 2× to 1.5× | {"display":"DP-2","scale":"1.5"}"#,
                r#"set the brightness of Built-in display back from 41% to 62% | {"brightness":62.0,"display":"eDP-1"}"#,
            ]
        );
        assert_eq!(gone, ["Eizo is not connected, so its scale can't be set back to 1×."]);
    }

    /// A new arrangement is told in words, and taken back while the same displays are there.
    #[test]
    fn an_arrangement_can_be_taken_back() {
        let display = |name: &str, title: &str, x: i32, width: i32| {
            json!({
                "name": name, "title": title, "on": true, "focused": false, "x": x, "y": 0, "width": width,
                "height": 1000, "mode": "", "modes": "", "scale": 1, "scales": "1", "rotation": "0",
            })
        };
        let both = [display("DP-1", "Dell", 0, 2000), display("eDP-1", "Built-in display", 2000, 1000)];
        let change =
            |id: i32, now: &str| json!({"id": id.to_string(), "name": "displays.arrange", "now": now, "at": id});
        let log = [
            change(6, "Displays: DP-1=0x0 eDP-1=0x-1000 → DP-1=0x0 eDP-1=2000x0"),
            change(5, "Displays: taken back"),
            change(4, "Displays: DP-1=0x0 eDP-1=0x-1000 → DP-1=0x0 eDP-1=9x-1000"),
            change(3, "Displays: DP-1=1000x0 eDP-1=0x0 → DP-1=0x0 eDP-1=0x-1000"),
            // As it was logged once.
            change(2, "Taken back"),
            change(1, ""),
        ];
        let said = |displays: &[serde_json::Value]| {
            let mut s = AppState::default();
            for (metric, rows) in [(Metric::DisplaysConnected, displays), (Metric::AtmosChanges, &log)] {
                s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
            }
            let back = |b: &Button| match &b.does {
                Does::Run(call) => call.request()["value"]["layout"].as_str().unwrap().to_string(),
                _ => panic!("{}", b.label),
            };
            changes(&s)
                .iter()
                .map(|e| (e.detail.clone(), e.buttons.first().map(back).unwrap_or_default()))
                .collect::<Vec<_>>()
        };
        let want = [
            ("Built-in display above Dell → Dell left of Built-in display", "DP-1=0x0 eDP-1=0x-1000"),
            ("Taken back", ""),
            ("Built-in display above Dell, moved along", "DP-1=0x0 eDP-1=0x-1000"),
            ("Built-in display left of Dell → Built-in display above Dell", "DP-1=1000x0 eDP-1=0x0"),
            ("Taken back", ""),
            ("", ""),
        ];
        assert_eq!(said(&both), want.map(|(a, b)| (a.to_string(), b.to_string())));
        assert!(said(&both[..1]).iter().all(|(_, back)| back.is_empty()), "one is gone");

        let rows = |all: &[serde_json::Value]| -> Vec<DisplaysConnectedRow> {
            all.iter().map(|row| serde_json::from_value(row.clone()).unwrap()).collect()
        };
        let to = |now: &str| DisplayChanged {
            name: "displays.arrange".into(),
            display: "Displays".into(),
            was: "DP-1=1000x0 eDP-1=0x0".into(),
            now: now.into(),
        };
        let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x0")], &rows(&both), &[]);
        assert_eq!(backs[0].0, "arrange the displays as before: Built-in display left of Dell");
        assert_eq!(backs[0].1.request()["value"], json!({"layout": "DP-1=1000x0 eDP-1=0x0"}));
        assert!(gone.is_empty());
        // Somebody has moved them since, or one is gone.
        let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x5")], &rows(&both), &[]);
        assert!(backs.is_empty() && gone.is_empty());
        let (backs, gone) = displays_back(&[to("DP-1=0x0 eDP-1=2000x0")], &rows(&both[..1]), &[]);
        assert!(backs.is_empty() && gone.len() == 1);
    }

    /// What is on or off is told by what was done, and goes back by the opposite, while it still is so.
    #[test]
    fn what_was_switched_can_be_switched_back() {
        let mut s = AppState::default();
        let app = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "command": "", "comment": "", "source": "", "icon": "", "on": on, "at_login": on});
        let row = |id: i32, name: &str, now: &str| json!({"id": id.to_string(), "name": name, "now": now, "at": id});
        let agent =
            |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "connected": on, "can_connect": true});
        let hook = |path: &str, on: bool| json!({"path": path, "name": "20-show.sh", "event": "font-set", "on": on});
        for (metric, rows) in [
            (Metric::AgentsInstalled, vec![agent("grok", "Grok", false), agent("pi", "Pi", false)]),
            (Metric::AppsStartup, vec![app("tray", "Tray", true), app("a", "Twice", true), app("b", "Twice", true)]),
            (Metric::AppsInstalled, vec![app("firefox", "Firefox", false), app("tray", "Tray", true)]),
            (Metric::HooksScripts, vec![hook("font-set.d/20-show.sh.sample", false)]),
            (
                Metric::AtmosChanges,
                vec![
                    row(9, "agents.connect", "Grok: Off"),
                    row(8, "agents.connect", "Grok: On"),
                    // Somebody has disconnected it since.
                    row(7, "agents.connect", "Pi: On"),
                    row(6, "apps.set_startup", "Tray: On"),
                    row(5, "apps.set_startup", "Firefox: Off"),
                    row(4, "apps.set_startup", "Twice: On"),
                    row(3, "hooks.set", "font-set.d/20-show.sh: Off"),
                    row(2, "hooks.set", "font-set.d/20-show.sh.sample: On"),
                    row(1, "environment.set", "MODE: On"),
                ],
            ),
        ] {
            s.metrics.put(metric, serde_json::from_value(json!({"state": "ok", "at": 1, "rows": rows})).unwrap());
        }
        let back = |b: &Button| match &b.does {
            Does::Run(call) => call.request()["value"].to_string(),
            _ => panic!("{}", b.label),
        };
        let said: Vec<_> = changes(&s)
            .into_iter()
            .map(|e| format!("{} | {} | {}", e.title, e.detail, e.buttons.first().map(back).unwrap_or_default()))
            .collect();
        let want = [
            r#"Agentic: Disconnected | Grok | {"id":"grok","on":true}"#,
            "Agentic: Connected | Grok · taken back | ",
            "Agentic: Connected | Pi | ",
            r#"Applications: Starts at login | Tray | {"id":"tray","on":false}"#,
            r#"Applications: No longer starts at login | Firefox | {"id":"firefox","on":true}"#,
            "Applications: Starts at login | Twice | ",
            r#"Hooks: Switched off | Show | {"on":true,"path":"font-set.d/20-show.sh.sample"}"#,
            "Hooks: Switched on | Show · taken back | ",
            "Environment: Set | MODE: On | ",
        ];
        assert_eq!(said, want);
    }
}

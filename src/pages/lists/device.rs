//! Parts of the machine, and what it is connected to.

use super::{entries, in_memory, joined, storage, whole};
use crate::metrics::{
    Action, AudioProgramsRow, BluetoothDevicesRow, BluetoothNearbyRow, Call, DiagnosticsCrashesRow,
    DiagnosticsHardwareRow, DisksDrivesRow, DisksMountedRow, DriversFirmwareRow, HardwareGraphicsRow,
    HardwareMemoryRow, Metric, NetworkInterfacesRow, NetworkVpnsRow, NetworkWifiNetworksRow, Unit, span,
};
use crate::pages::{Button, Entry, Mark, Slide, Strength};
use crate::state::{AppState, Field, Lever};

/// What plays sound now, each as loud as it is by itself: the volume of the machine is on top of that.
pub fn sounding(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AudioProgramsRow| {
        let mute = Call::new(Action::AudioMuteProgram).with("program", &*r.name).with("on", !r.muted);
        let lever = Lever::of(Metric::AudioVolume, &r.name);
        let slide = Slide { label: "", lever, value: Some(r.volume), none: "", mute: Some((r.muted, mute)) };
        Entry { slide: Some(slide), ..Entry::new(r.name.clone(), r.name).mark(Mark::App(r.icon)) }
    })
}

pub fn graphics(s: &AppState) -> Vec<Entry> {
    entries(s, |r: HardwareGraphicsRow| {
        Entry::new(r.address, r.name)
            .value(r.memory.map(|m| format!("{} memory", whole(in_memory(m)))).unwrap_or_default())
    })
}

pub fn graphics_drivers(s: &AppState) -> Vec<Entry> {
    entries(s, |r: HardwareGraphicsRow| {
        let none = r.driver.is_empty();
        let driver = if none { "No driver".to_string() } else { r.driver };
        let driver = r.version.map_or(driver.clone(), |version| format!("{driver} {version}"));
        Entry::new(r.address, r.name).value(driver).alert(none)
    })
}

/// As many modules as a desktop has slots for, where it matters which is in which.
const SLOTS: usize = 4;

/// The memory modules. More than anyone could put in are one row if they are all alike.
pub fn memory(s: &AppState) -> Vec<Entry> {
    let about = |r: &HardwareMemoryRow| joined(&[&r.maker, &r.kind, &r.speed]);
    let all = s.metrics.table::<HardwareMemoryRow>();
    let first = all.first().filter(|_| all.len() > SLOTS);
    if let Some(first) = first.filter(|first| all.iter().all(|r| r.size == first.size && about(r) == about(first))) {
        let title = format!("{} modules of {}", all.len(), whole(in_memory(first.size)));
        let total = whole(in_memory(all.iter().map(|r| r.size).sum()));
        return vec![Entry::new("alike", title).detail(about(first)).value(total)];
    }
    entries(s, |r: HardwareMemoryRow| {
        let about = about(&r);
        Entry::new(r.slot.clone(), r.slot).detail(about).value(whole(in_memory(r.size)))
    })
}

/// Programs that crashed, and whether one hears of it. Those that did most often come first, and of as many the
/// latest. Their other order is that of the names.
pub fn crashed(s: &AppState) -> Vec<Entry> {
    let silent = s.metrics.flag(Metric::TweaksCrashReports) == Some(false);
    let mut all = s.metrics.table::<DiagnosticsCrashesRow>();
    let mut names: Vec<_> = all.iter().map(|r| r.name.to_lowercase()).collect();
    names.sort();
    all.sort_by(|a, b| b.times.total_cmp(&a.times));
    let entry = |r: DiagnosticsCrashesRow| {
        let call = Call::new(Action::DiagnosticsNotifyCrashes).with("name", r.name.clone()).with("on", !r.notify);
        let times = match r.times {
            0.0 => "No crashes".into(),
            1.0 => "1 crash".into(),
            times => format!("{} crashes", Unit::Count.format(times)),
        };
        let place = names.partition_point(|name| *name < r.name.to_lowercase());
        // First when, as the end is cut off where there is little room.
        let last = r.last.map(|at| format!("Last crash {}", Unit::Moment.format(at))).unwrap_or_default();
        let mut entry = Entry::new(r.name.clone(), r.name.clone())
            .detail(joined(&[&last, &r.path]))
            .value(times)
            .weight(-(place as f64));
        if r.times > 0.0 {
            entry =
                entry.button(Button::run("Diagnose", Call::new(Action::DiagnosticsDiagnoseCrash).with("name", r.name)));
        }
        match silent {
            true => entry.locked("Notify", "Turn on Notify me about crashes on the Tweaks page first."),
            false => entry.switch("Notify", r.notify, call),
        }
    };
    all.into_iter().map(entry).collect()
}

/// Whether each part works. What Omarchy says of one that does is mostly of no use.
pub fn checked(s: &AppState) -> Vec<Entry> {
    entries(s, |r: DiagnosticsHardwareRow| {
        let part = match r.part.as_str() {
            "wifi" => "Wi-Fi".into(),
            "audio-output" => "Speakers".into(),
            "audio-input" => "Microphone".into(),
            "panel" => "Built-in display".into(),
            "backlight" => "Display brightness".into(),
            other => crate::pages::capital(other),
        };
        let about = match (r.part.as_str(), r.result.as_str()) {
            ("audio-output" | "audio-input" | "backlight", "pass") => String::new(),
            ("bluetooth", "pass") => "Turned on".into(),
            _ => crate::pages::capital(&r.about),
        };
        let result = match r.result.as_str() {
            "pass" => "Works",
            "fail" => "Problem found",
            _ => "Not checked",
        };
        Entry::new(r.part.clone(), part).detail(about).value(result).alert(r.result == "fail")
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
pub(super) fn volume(path: &str) -> String {
    match path {
        "/" => "System".into(),
        "/home" => "Home folders".into(),
        "/boot" | "/efi" | "/boot/efi" => "Startup files".into(),
        _ => path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(path).into(),
    }
}

pub(super) fn show_usage(path: &str) -> Button {
    Button::run("Show disk usage", Call::new(Action::DisksShowUsage).with("path", path))
}

pub fn mounts(s: &AppState) -> Vec<Entry> {
    let home = s.metrics.table::<DisksMountedRow>().iter().any(|r| r.path == "/home");
    entries(s, |r: DisksMountedRow| {
        let share = if r.size > 0.0 { r.used / r.size } else { 0.0 };
        // Before what matters less, which a narrow window has no room for.
        let encrypted = r.encrypted.map_or("", |yes| if yes { "Encrypted" } else { "Not encrypted" });
        let detail = joined(&[&r.path, encrypted, &r.device, &r.kind]);
        let mut entry = Entry::new(r.path.clone(), volume(&r.path)).detail(detail);
        entry.level = Some(share);
        // The page has a button for the disk with the home folder, which mostly is that of the system.
        if r.explorable == Some(true) && (r.path != "/" || home) {
            entry.asides.push(show_usage(&r.path));
        }
        entry.value(format!("{} of {} free", storage(r.free), whole(storage(r.size)))).alert(share > 0.95)
    })
}

/// The names of disks by where each is, for a sentence.
pub(super) fn volumes<'a>(paths: impl Iterator<Item = &'a str>) -> String {
    let names = paths.map(|path| match volume(path) {
        // Of a folder it is only the name that somebody gave it.
        name if path.ends_with(&format!("/{name}")) => format!("“{name}”"),
        name => name,
    });
    names.collect::<Vec<_>>().join(", ")
}

pub fn drives(s: &AppState) -> Vec<Entry> {
    let mounted = s.metrics.table::<DisksMountedRow>();
    entries(s, |r: DisksDrivesRow| {
        let on_it = mounted.iter().filter(|disk| disk.drive.as_ref() == Some(&r.device));
        let names = volumes(on_it.map(|disk| &*disk.path));
        let contains = if names.is_empty() { names } else { format!("Contains {names}") };
        let temperature = r.temperature.map(|v| Unit::Celsius.format(v)).unwrap_or_default();
        let worn = r.worn.map(|v| format!("{} worn", Unit::Percent.format(v))).unwrap_or_default();
        let hours = r.hours.map(|v| format!("{} of use", span(v * 3600.0))).unwrap_or_default();
        let written = r.written.map(|v| format!("{} written", whole(storage(v)))).unwrap_or_default();
        // An NVMe drive also says why.
        let (health, why) = r.health.split_once(": ").unwrap_or((&r.health, ""));
        let why = crate::pages::capital(why);
        let detail =
            joined(&[&why, &r.kind, &whole(storage(r.size)), &contains, &temperature, &worn, &hours, &written]);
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
        // Of a saved one it asks no password.
        let state = match (r.connected, r.saved) {
            (true, _) => "Connected",
            (false, true) => "Saved",
            (false, false) => "",
        };
        let entry = Entry::new(r.name.clone(), r.name.clone()).mark(Mark::Wifi(strength)).detail(joined(&[
            state,
            strength.word(),
            if r.secure { "Secured" } else { "Open to anyone" },
        ]));
        let entry = if r.connected {
            // With it a phone joins without anybody typing the password.
            let share = Button::run("Show QR code", Call::new(Action::NetworkWifiShare));
            entry.button(Button::run("Disconnect", Call::new(Action::NetworkWifiLeave))).aside(share)
        } else {
            let connect = Button {
                title: Some(format!("Connect to {}", r.name)),
                ..Button::run("Connect", Call::new(Action::NetworkWifiJoin).with("name", r.name.clone()))
            };
            entry.button(if r.secure && !r.saved {
                connect.tells("Enter the password of this network.").field(Field::new("password", "Password").secret())
            } else {
                connect
            })
        };
        if !r.saved {
            return entry;
        }
        let forget = Button::run("Forget", Call::new(Action::NetworkWifiForget).with("name", r.name));
        entry.aside(forget.confirm("You will need the password to connect to this network again."))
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
        let kind = if docker { "Docker network" } else { &r.kind };
        // The device of a Docker network is named after an id, which says nothing.
        let (called, device) = r.network.as_deref().map_or((&*r.name, ""), |network| (network, &r.name));
        let title = joined(&[kind, called]);
        let value = match (r.state.as_str(), r.kind.as_str()) {
            _ if !r.address.is_empty() => r.address,
            ("unavailable", "Ethernet") => "No cable".into(),
            ("unavailable", "Wi-Fi") => "Off".into(),
            ("disconnected", _) => "Not connected".into(),
            (state, _) => crate::pages::titled(state),
        };
        let connection = if r.connection == r.name { "" } else { &r.connection };
        Entry::new(r.name.clone(), title).detail(joined(&[device, connection, &r.hardware])).value(value)
    };
    all.into_iter().map(entry).collect()
}

pub fn vpns(s: &AppState) -> Vec<Entry> {
    entries(s, |r: NetworkVpnsRow| {
        let flip = Call::new(Action::NetworkVpn).with("id", r.id.clone()).with("on", !r.on);
        let kind = if r.kind == r.name { String::new() } else { r.kind };
        Entry::new(r.id, r.name).detail(joined(&[&kind, &r.needs.unwrap_or_default()])).switch("Connected", r.on, flip)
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
            .aside(
                Button::run("Forget", call(Action::BluetoothForget))
                    .confirm("You will need to pair this device again to use it."),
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

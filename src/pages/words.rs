//! Names of settings and values, for people.

use super::places::home_of;
use super::{Button, Item, Section, of};
use crate::hub::Hub;
use crate::metrics::{Action, Call, Kind, Metric, Unit, Value};
use crate::state::AppState;

/// Whether a value is often needed outside this window, in a terminal or in a report.
pub fn is_of_use_elsewhere(metric: Metric) -> bool {
    use Metric as M;
    matches!(
        metric,
        M::NetworkAddress
            | M::NetworkGateway
            | M::NetworkDnsServers
            | M::HardwareProcessor
            | M::HardwareMainboard
            | M::HardwareBios
            | M::DriversMesa
            | M::SystemOmarchy
            | M::SystemKernel
            | M::AccountsUser
            | M::SecuritySshCommand
    )
}

/// Whether a value is a list that can be long, and needs the whole width of its row.
pub fn is_a_list(metric: Metric) -> bool {
    metric == Metric::NetworkDnsServers
}

/// A setting's value as its page writes it.
pub fn write(metric: Metric, value: &Value) -> String {
    match (metric, value) {
        (Metric::AccountsGitName | Metric::AccountsGitEmail, Value::Text(text)) if text.is_empty() => "Not set".into(),
        (Metric::BarWeatherLocation, Value::Text(text)) if text.is_empty() => "Automatic".into(),
        (Metric::IdleDim | Metric::IdleLock | Metric::IdleScreensaver | Metric::IdleSuspend, Value::Number(0.0)) => {
            "Never".into()
        }
        // The kernel has none of the two as a share while it is a number of bytes.
        (Metric::TweaksDirtyRatio | Metric::TweaksDirtyBackground, Value::Number(0.0)) => "Fixed".into(),
        (Metric::WindowsInactiveOpacity, Value::Number(v)) => Unit::Percent.format(v * 100.0),
        (
            Metric::AccessibilityZoom | Metric::InputScrollFactor | Metric::InputTouchpadScrollFactor,
            Value::Number(v),
        ) => {
            format!("{}×", (v * 100.0).round() / 100.0)
        }
        // As `uptime` has it, and as wide with every reading.
        (Metric::SystemLoad, Value::Number(v)) => format!("{v:.2}"),
        // Adding zero turns -0 into 0.
        (Metric::InputSensitivity, Value::Number(v)) => {
            format!("{:.2}", (v * 100.0).round() / 100.0 + 0.0)
        }
        // There is a button beside it.
        (Metric::SystemRestartNeeded, Value::Text(why)) => match why.as_str() {
            "Yes, the kernel was updated" => "Kernel updated".into(),
            "Yes, Hyprland was updated" => "Hyprland updated".into(),
            "Yes, Omarchy asks for it" => "Yes".into(),
            _ => why.clone(),
        },
        // "Set up" is what the button beside "Not set up" says.
        (Metric::SecurityFingerprint | Metric::SecurityKey, Value::Text(text)) if text == "Set up" => "Ready".into(),
        (Metric::AccountsPicture, Value::Text(path)) => crate::paths::short(path),
        (_, Value::Text(path)) if is_folder(metric) => crate::paths::short(path),
        (Metric::SystemChannel, Value::Text(name)) if name == "rc" => "Release candidate".into(),
        (Metric::SystemChannel, Value::Text(name)) => titled(name),
        (_, Value::Text(text)) if metric.options().is_some() => option_label(metric, text),
        _ => metric.format(value),
    }
}

/// What is read, with how long it has been so where that is known: "Recording · 2:14".
pub fn write_with_time(s: &AppState, metric: Metric, value: &Value) -> String {
    let said = write(metric, value);
    let time = s.metrics.number(Metric::CaptureRecordingTime);
    match time.filter(|_| metric == Metric::CaptureRecording && *value == Value::Flag(true)) {
        Some(time) => format!("{said} · {}", clock(time)),
        None => said,
    }
}

/// A time as recorders show it: "0:07", "12:30", "1:02:09".
fn clock(seconds: f64) -> String {
    let all = seconds as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// What the row of a setting says below its name.
pub fn hint(metric: Metric) -> &'static str {
    let items = Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items);
    let hint = |item: &'static Item| match item {
        Item::Set(of, _, hint) if *of == metric => Some(*hint),
        _ => None,
    };
    items.filter_map(hint).next().unwrap_or_default()
}

/// Whether its text may be left empty, which its hint then says the meaning of.
pub fn may_be_empty(metric: Metric) -> bool {
    metric == Metric::BarWeatherLocation
}

/// Whether its text is where a folder is, which nobody should have to type.
pub fn is_folder(metric: Metric) -> bool {
    matches!(metric, Metric::CaptureScreenshotFolder | Metric::CaptureRecordingFolder)
}

/// The button that opens such a folder, and what that is called.
pub fn opens(metric: Metric) -> Option<(Button, &'static str)> {
    let (recordings, about) = match metric {
        Metric::CaptureScreenshotFolder => (false, "Screenshots folder"),
        Metric::CaptureRecordingFolder => (true, "Recordings folder"),
        _ => return None,
    };
    let call = Call::new(Action::CaptureOpenFolder).with("recordings", recordings);
    Some((Button::run("Open", call), about))
}

/// The name of an option that is always the same.
pub fn option_label(metric: Metric, value: &str) -> String {
    match (metric, value) {
        (Metric::PowerProfile, "power-saver") => "Saver".into(),
        (Metric::InputCapsLock, "omarchy") => "Compose, Shift for caps".into(),
        (Metric::InputCapsLock, "caps") => "Caps Lock".into(),
        (Metric::InputCapsLock, "escape") => "Escape".into(),
        (Metric::InputCapsLock, "ctrl") => "Control".into(),
        (Metric::WindowsCorners, "theme") => "Match theme".into(),
        (Metric::BarClock | Metric::BarClockSide, _) => clock_example(value),
        (Metric::BarWeatherUnits, "metric") => "Celsius".into(),
        (Metric::BarWeatherUnits, "imperial") => "Fahrenheit".into(),
        (Metric::BarBackground, "none") => "Clear".into(),
        (Metric::BarBackground, "opaque") => "Solid".into(),
        (Metric::DockBackground, "auto") => "Automatic".into(),
        (Metric::DockBackground, "none") => "Clear".into(),
        (Metric::DockVisibility, "first-app") => "Until a window opens".into(),
        (Metric::DockVisibility, "hidden") => "Only when pointed at".into(),
        (Metric::DockVisibility, "off") => "Never".into(),
        (Metric::CaptureScreenshotFormat, "webp") => "WebP".into(),
        (Metric::CaptureRecordingSound, "both") => "Desktop and microphone".into(),
        (Metric::CaptureRecordingWebcam, "none") => "Off".into(),
        (Metric::CaptureRecordingFormat, "webm") => "WebM".into(),
        (Metric::CaptureScreenshotFormat | Metric::CaptureRecordingFormat, _) => value.to_uppercase(),
        _ => titled(value),
    }
}

/// What the clock on the bar shows in a format, as atmosd says it. This is for a change in the log, whose
/// page may not have been open. One that somebody wrote is told as it is.
fn clock_example(format: &str) -> String {
    let example = match format {
        "dddd HH:mm" => "Sunday 14:30",
        "dddd h:mm AP" => "Sunday 2:30 PM",
        "dddd HH:mm:ss" => "Sunday 14:30:05",
        "dddd h:mm:ss AP" => "Sunday 2:30:05 PM",
        "HH:mm" => "14:30",
        "h:mm AP" => "2:30 PM",
        "ddd d MMM HH:mm" => "Sun 3 May 14:30",
        "ddd d MMM h:mm AP" => "Sun 3 May 2:30 PM",
        "d MMMM 'W'ww yyyy" => "3 May W18 2026",
        "yyyy-MM-dd HH:mm" => "2026-05-03 14:30",
        "HH\n—\nmm" => "14 — 30",
        "h\n—\nmm\nAP" => "2 — 30 PM",
        "dd\nMMM\n'W'ww\n''yy" => "03 May W18 '26",
        "HH\nmm" => "14 30",
        own => return own.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    example.into()
}

/// `power-saver` as `Power saver`.
pub(super) fn titled(slug: &str) -> String {
    capital(&slug.replace(['-', '_'], " "))
}

/// Why something isn't there. Most reasons say it all: "No battery", "Night light is off". What names a
/// program or a file is about how it was looked for, and doesn't.
pub fn absent(reason: &str) -> String {
    let within = ["Atmos service", "no such file", "doesn't exist", "is not installed", "is not running"];
    if within.iter().any(|part| reason.contains(part)) {
        return format!("Not available: {reason}");
    }
    capital(reason)
}

/// Words with a capital in front.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// A value as atmosd's log writes it, or None when it isn't one of this metric.
pub(crate) fn logged(metric: Metric, text: &str) -> Option<Value> {
    match metric.kind() {
        Kind::Toggle => text.parse().ok().map(Value::Flag),
        Kind::Level | Kind::Timeseries => text.parse().ok().map(Value::Number),
        Kind::Choice | Kind::Text | Kind::Fact => Some(Value::Text(text.into())),
        Kind::Table => None,
    }
}

/// The page of an action that atmosd logs, and what was done there.
pub(crate) fn deed(action: Action) -> Option<(Hub, &'static str)> {
    use Action as A;
    Some(match action {
        A::AccountsSetPicture => (Hub::Accounts, "Picture"),
        A::AgentsConnect => (Hub::Agentic, "Connected"),
        A::AppearanceAddWallpaper => (Hub::Appearance, "Wallpaper added"),
        A::AppearanceRemoveIconSet => (Hub::Appearance, "Icon set removed"),
        A::AppearanceRemoveTheme => (Hub::Appearance, "Theme removed"),
        A::AppearanceRemoveWallpaper => (Hub::Appearance, "Wallpaper removed"),
        A::AppsAddTerminal => (Hub::Applications, "Terminal app added"),
        A::AppsAddWeb => (Hub::Applications, "Web app added"),
        A::AppsSetStartup => (Hub::Applications, "Starts at login"),
        A::IdleDrawScreensaver | A::IdleRestoreScreensaver => (Hub::Idle, "Screensaver text"),
        A::HooksAdd => (Hub::Hooks, "Script added"),
        A::HooksRemove => (Hub::Hooks, "Script removed"),
        A::InputAddCompose => (Hub::Input, "Compose sequence added"),
        A::InputChangeCompose => (Hub::Input, "Compose sequence changed"),
        A::InputRemoveCompose => (Hub::Input, "Compose sequence removed"),
        A::KeysAddShortcut => (Hub::Keybindings, "Shortcut added"),
        A::KeysChangeShortcut => (Hub::Keybindings, "Shortcut changed"),
        A::KeysRemoveShortcut => (Hub::Keybindings, "Shortcut removed"),
        A::BarRemovePlugin => (Hub::Bar, "Plugin removed"),
        A::BarSetWidget => (Hub::Bar, "On the bar"),
        A::BluetoothForget => (Hub::Bluetooth, "Forgotten"),
        A::BluetoothPair => (Hub::Bluetooth, "Paired"),
        A::DiagnosticsNotifyCrashes => (Hub::Diagnostics, "Crash notifications"),
        A::DisplaysArrange => (Hub::Displays, "Arrangement"),
        A::DisplaysSetBrightness => (Hub::Displays, "Brightness"),
        A::DisplaysSetMode => (Hub::Displays, "Resolution"),
        A::DisplaysSetRotation => (Hub::Displays, "Rotation"),
        A::DisplaysSetScale => (Hub::Displays, "Scale"),
        A::DockMove => (Hub::Bar, "Moved in the dock"),
        A::DockPin => (Hub::Bar, "Added to the dock"),
        A::DockUnpin => (Hub::Bar, "Removed from the dock"),
        A::EnvironmentRemove => (Hub::Environment, "Variable removed"),
        A::EnvironmentSet => (Hub::Environment, "Variable set"),
        A::HooksSet => (Hub::Hooks, "Script changed"),
        A::NetworkWifiForget => (Hub::Network, "Forgotten"),
        A::NetworkWifiJoin => (Hub::Network, "Connected"),
        A::ProfilesRemove => (Hub::Profiles, "Removed"),
        A::ProfilesSave => (Hub::Profiles, "Saved"),
        A::ProfilesUpdate => (Hub::Profiles, "Updated"),
        A::ProfilesUse => (Hub::Profiles, "Used"),
        A::ServicesDisable => (Hub::Services, "No longer starts automatically"),
        A::ServicesEnable => (Hub::Services, "Starts automatically"),
        A::ServicesStart => (Hub::Services, "Started"),
        A::ServicesStop => (Hub::Services, "Stopped"),
        A::WorkspacesAssign => (Hub::Workspaces, "Display assigned"),
        A::WorkspacesSetLayout => (Hub::Windows, "Tiling layout"),
        A::WorkspacesRelease => (Hub::Workspaces, "Display unassigned"),
        _ => return None,
    })
}

/// What the pages call a setting or an action, by its name, after the page it is on: a width alone
/// could be anything's.
pub(crate) fn label(name: &str) -> Option<String> {
    if let Some((hub, what)) = Action::from_name(name).and_then(deed) {
        return Some(format!("{}: {what}", hub.label()));
    }
    let all = Hub::ALL.iter().filter(|&&hub| hub != Hub::Home).flat_map(|&hub| of(hub).iter().map(move |s| (hub, s)));
    all.flat_map(|(hub, s)| s.items.iter().map(move |item| (hub, item))).find_map(|(hub, item)| match item {
        Item::Set(metric, label, _) | Item::With(metric, label, ..) if metric.name() == name => {
            Some(format!("{}: {label}", hub.label()))
        }
        Item::Draw(drawing, _) => {
            let (_, label, _) = drawing.chooses().filter(|(metric, ..)| metric.name() == name)?;
            Some(format!("{}: {label}", hub.label()))
        }
        _ => {
            let runs = item.runs();
            let run = runs.iter().find(|run| run.action.name() == name)?;
            Some(format!("{}: {}", hub.label(), run.label))
        }
    })
}

/// What the pages call something they only show: its chart, or else the section it is in.
pub fn shown_as(metric: Metric) -> Option<String> {
    let charted = |section: &Section| {
        section.items.iter().find_map(|item| match item {
            Item::Chart(of, label) if *of == metric => Some(*label),
            _ => None,
        })
    };
    let chart = of(Hub::Monitor).iter().find_map(charted).map(|label| (Hub::Monitor, label));
    let (hub, name) = chart.or_else(|| home_of(metric).map(|home| (home.hub, home.section)))?;
    // A section may be called like its page.
    Some(if name == hub.label() { name.into() } else { format!("{}: {name}", hub.label()) })
}

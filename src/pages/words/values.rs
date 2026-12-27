//! Values as the pages write them.

use super::hints::is_folder;
use super::titled;
use crate::metrics::{Metric, Unit, Value};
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
        (
            Metric::BarWeatherLocation | Metric::FilmAudioLanguages | Metric::FilmSubtitleLanguages,
            Value::Text(text),
        ) if text.is_empty() => "Automatic".into(),
        (
            Metric::IdleDim
            | Metric::IdleLock
            | Metric::IdleScreensaver
            | Metric::IdleSuspend
            | Metric::InputHidePointer,
            Value::Number(0.0),
        ) => "Never".into(),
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
        // "Set up" is what the button beside "Not set up" says.
        (Metric::SecurityFingerprint | Metric::SecurityKey, Value::Text(text)) if text == "Set up" => "Ready".into(),
        (Metric::AccountsPicture, Value::Text(path)) => crate::paths::short(path),
        (_, Value::Text(path)) if is_folder(metric) => crate::paths::short(path),
        (Metric::SystemChannel, Value::Text(name)) => channel(name).0,
        (_, Value::Text(text)) if metric.options().is_some() => option_label(metric, text),
        _ => metric.format(value),
    }
}

/// What a channel of Omarchy's releases is called, and what is in it.
pub fn channel(id: &str) -> (String, &'static str) {
    let (name, about) = match id {
        "stable" => ("Stable", "Tested releases, for everyday use."),
        "rc" => ("Release candidate", "The next release, while it is being tested."),
        "edge" => ("Edge", "The newest changes, which can break things."),
        "dev" => ("Development", "Omarchy's source code, for those who work on it."),
        other => return (titled(other), ""),
    };
    (name.into(), about)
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

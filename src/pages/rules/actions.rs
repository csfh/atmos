//! What an action needs before it can be of use.

use std::borrow::Cow;

use crate::metrics::{Action, Metric, State, Step};
use crate::pages::Button;
use crate::phrases::sentence;
use crate::state::AppState;

/// What starts the service that a setting is read from, if that is all it lacks.
pub fn starts(mend: Option<&Step>) -> Option<Button> {
    let call = mend?.call().filter(|call| call.action == Action::ServicesStart)?;
    Some(Button::run("Start service", call))
}

/// What stands in place of the button of an action, and below its name, where the action first has to be set up.
pub fn instead(s: &AppState, action: Action) -> Option<(Button, &'static str)> {
    let mend = s.metrics.get(Metric::PowerHibernation).mend.as_ref().filter(|_| action == Action::PowerHibernate)?;
    Some((
        Button::run("Set up", mend.call()?),
        "Needs as much disk space as there is memory. Opens in a terminal window.",
    ))
}

/// What an action lacks, by the readings that tell whether it is there.
fn missing(s: &AppState, action: Action) -> Option<&'static str> {
    let told_by: &[Metric] = match action {
        Action::NetworkWifiScan | Action::NetworkWifiJoin => &[Metric::NetworkWifi],
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect => &[Metric::BluetoothPowered],
        Action::AudioTest => &[Metric::AudioMuted],
        Action::AudioTestMicrophone => &[Metric::AudioMicrophoneMuted, Metric::AudioMuted],
        _ => return None,
    };
    // It is there in all other cases, as far as anyone knows.
    told_by.iter().find_map(|metric| match s.metrics.get(*metric).lacks.as_deref()? {
        "Wi-Fi adapter" => Some("Needs a Wi-Fi adapter."),
        "NetworkManager" => Some("Needs NetworkManager to be running."),
        "Bluetooth adapter" => Some("Needs a Bluetooth adapter."),
        "the Bluetooth service" => Some("Needs the Bluetooth service to be running."),
        "microphone" => Some("Needs a microphone."),
        "speakers or headphones" => Some("Needs speakers or headphones."),
        _ => None,
    })
}

/// Why this machine can't suspend or hibernate, by what atmosd says of the one or the other.
fn sleepless(s: &AppState, metric: Metric) -> Option<Cow<'static, str>> {
    let now = s.metrics.get(metric);
    match (now.state, &now.mend) {
        (State::Unavailable, Some(_)) => Some("Set up hibernation first.".into()),
        (State::Unavailable, None) => {
            Some(sentence(now.reason.as_deref().unwrap_or("this machine can't sleep")).into())
        }
        _ => None,
    }
}

/// What to do first, for an action that can only fail as things are now.
pub fn action_waits_for(s: &AppState, action: Action) -> Option<Cow<'static, str>> {
    match action {
        Action::PowerSuspend => sleepless(s, Metric::IdleSuspend),
        Action::PowerHibernate => sleepless(s, Metric::PowerHibernation),
        _ => missing(s, action).or_else(|| to_change(s, action)).map(Cow::from),
    }
}

/// What has to be set another way first.
fn to_change(s: &AppState, action: Action) -> Option<&'static str> {
    let off = |radio| s.metrics.flag(radio) == Some(false);
    let on = |mute| s.metrics.flag(mute) == Some(true);
    let silent = |volume| s.metrics.number(volume) == Some(0.0);
    let cannot = |metric| s.metrics.get(metric).state == State::Unavailable;
    // Known to be none, and not only unread.
    let none_added = |table| {
        let table = s.metrics.get(table);
        matches!(table.state, State::Ok | State::Stale) && !table.rows.iter().any(|row| row["own"] == true)
    };
    match action {
        Action::NetworkWifiScan | Action::NetworkWifiJoin if off(Metric::NetworkWifi) => Some("Turn on Wi-Fi first."),
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect if off(Metric::BluetoothPowered) => {
            Some("Turn on Bluetooth first.")
        }
        Action::AppearanceUpdateThemes if none_added(Metric::AppearanceThemes) => Some("No themes were added."),
        Action::AppearanceUpdateIconSets if none_added(Metric::AppearanceIconSets) => Some("No icon sets were added."),
        Action::NotificationsTest if on(Metric::NotificationsDoNotDisturb) => Some("Turn off Do Not Disturb first."),
        Action::PowerFirmware if cannot(Metric::PowerFirmwareSettings) => Some("Needs a machine with UEFI firmware."),
        Action::AudioTestMicrophone if on(Metric::AudioMicrophoneMuted) => Some("Turn off Mute microphone first."),
        Action::AudioTestMicrophone if silent(Metric::AudioMicrophoneVolume) => {
            Some("Turn up Microphone volume first.")
        }
        // Not the switch right above it, which is off.
        Action::AudioTestMicrophone if on(Metric::AudioMuted) => Some("Turn off Mute under Output first."),
        Action::AudioTestMicrophone if silent(Metric::AudioVolume) => Some("Turn up Volume under Output first."),
        Action::AudioTest if on(Metric::AudioMuted) => Some("Turn off Mute first."),
        Action::AudioTest if silent(Metric::AudioVolume) => Some("Turn up Volume first."),
        // The desktop has one command for both, which would end it.
        Action::CaptureRecord if s.metrics.flag(Metric::CaptureRecording) == Some(true) => {
            Some("Stop the running recording first.")
        }
        _ => None,
    }
}

//! What an action needs before it can be of use.

use super::absent::has_no;
use super::sleepless;
use crate::metrics::{Action, Call, Metric, State};
use crate::pages::Button;
use crate::state::AppState;

/// What starts the service that a setting is read from, if that is all it lacks.
pub fn starts(reason: &str) -> Option<Button> {
    let unit = match reason.strip_suffix(" is not running")? {
        "the Bluetooth service" => "bluetooth.service",
        "NetworkManager" => "NetworkManager.service",
        "the power profile service" => "power-profiles-daemon.service",
        "the battery service" => "upower.service",
        _ => return None,
    };
    Some(Button::run("Start service", Call::new(Action::ServicesStart).with("name", unit).with("user", false)))
}

/// What stands in place of the button of an action, and below its name, where the action first has to be set up.
pub fn instead(s: &AppState, action: Action) -> Option<(Button, &'static str)> {
    let reason = s.metrics.get(Metric::PowerHibernation).reason.as_deref();
    (action == Action::PowerHibernate && reason == Some("hibernation is not set up")).then(|| {
        let button = Button::run("Set up", Call::new(Action::PowerSetUpHibernation));
        (button, "Needs as much disk space as there is memory. Opens in a terminal window.")
    })
}

/// What to do first, for an action that can only fail as things are now.
pub fn action_waits_for(s: &AppState, action: Action) -> Option<&'static str> {
    let off = |radio| s.metrics.flag(radio) == Some(false);
    let on = |mute| s.metrics.flag(mute) == Some(true);
    let silent = |volume| s.metrics.number(volume) == Some(0.0);
    // It is there in all other cases, as far as anyone knows.
    let lacks = |radio, what: &str| s.metrics.get(radio).reason.as_deref().is_some_and(|why| why.contains(what));
    let without = |radio| lacks(radio, " adapter");
    let cannot = |metric| s.metrics.get(metric).state == State::Unavailable;
    // Known to be none, and not only unread.
    let none_added = |table| {
        let table = s.metrics.get(table);
        matches!(table.state, State::Ok | State::Stale) && !table.rows.iter().any(|row| row["own"] == true)
    };
    let no_microphone = || has_no(s, Metric::AudioMicrophoneMuted, "microphone");
    let no_speakers = || has_no(s, Metric::AudioMuted, "speakers or headphones");
    match action {
        Action::NetworkWifiScan | Action::NetworkWifiJoin if without(Metric::NetworkWifi) => {
            Some("Needs a Wi-Fi adapter.")
        }
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect
            if without(Metric::BluetoothPowered) =>
        {
            Some("Needs a Bluetooth adapter.")
        }
        Action::NetworkWifiScan | Action::NetworkWifiJoin if lacks(Metric::NetworkWifi, "NetworkManager is not ") => {
            Some("Needs NetworkManager to be running.")
        }
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect
            if lacks(Metric::BluetoothPowered, "the Bluetooth service is not ") =>
        {
            Some("Needs the Bluetooth service to be running.")
        }
        Action::NetworkWifiScan | Action::NetworkWifiJoin if off(Metric::NetworkWifi) => Some("Turn on Wi-Fi first."),
        Action::BluetoothScan | Action::BluetoothPair | Action::BluetoothConnect if off(Metric::BluetoothPowered) => {
            Some("Turn on Bluetooth first.")
        }
        Action::AppearanceUpdateThemes if none_added(Metric::AppearanceThemes) => Some("No themes were added."),
        Action::AppearanceUpdateIconSets if none_added(Metric::AppearanceIconSets) => Some("No icon sets were added."),
        Action::NotificationsTest if on(Metric::NotificationsDoNotDisturb) => Some("Turn off Do Not Disturb first."),
        Action::PowerSuspend if cannot(Metric::IdleSuspend) => Some(sleepless(s, Metric::IdleSuspend)),
        Action::PowerHibernate if cannot(Metric::PowerHibernation) => Some(sleepless(s, Metric::PowerHibernation)),
        Action::PowerFirmware if cannot(Metric::PowerFirmwareSettings) => Some("Needs a machine with UEFI firmware."),
        Action::AudioTestMicrophone if no_microphone() => Some("Needs a microphone."),
        Action::AudioTest | Action::AudioTestMicrophone if no_speakers() => Some("Needs speakers or headphones."),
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

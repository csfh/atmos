//! What a setting waits for, what it lacks, and when it has no effect.

use super::hubs::{BY_KEYS, COMPOSE, KEEP_OPEN, KEEP_OPEN_ON, MOVE_APPS, NO_COMPOSE};
use super::{Button, Found, SEARCHED, absent};
use crate::hub::Hub;
use crate::metrics::{Action, Call, DisksMountedRow, DisplaysConnectedRow, InputDevicesRow, Metric, State};
use crate::state::AppState;

/// What to do first, for a setting that has no effect as others are now.
pub fn waits_for(s: &AppState, metric: Metric) -> Option<&'static str> {
    let upright = || s.metrics.text(Metric::BarPosition).map(|at| matches!(at, "left" | "right"));
    match metric {
        Metric::WindowsBlurSize if s.metrics.flag(Metric::WindowsBlur) == Some(false) => {
            Some("Turn on Blur to change this.")
        }
        Metric::IdleScreensaver if s.metrics.flag(Metric::IdleScreensaverEnabled) == Some(false) => {
            Some("Turn on Screensaver to change this.")
        }
        Metric::DisplaysNightLightTemperature if s.metrics.flag(Metric::DisplaysNightLight) == Some(false) => {
            Some("Turn on Night light to change this.")
        }
        Metric::WindowsGapsIn | Metric::WindowsGapsOut | Metric::WindowsBorder
            if s.metrics.flag(Metric::WindowsNoGaps) == Some(true) =>
        {
            Some("Turn off Remove gaps and borders to change this.")
        }
        Metric::BarHeight if upright() == Some(true) => Some("Only used when the bar is at the top or bottom."),
        Metric::BarWidth if upright() == Some(false) => Some("Only used when the bar is on the left or right."),
        _ => None,
    }
}

/// What else tells whether a setting is of use, where the setting doesn't say so itself. It may be on another
/// page.
pub fn told_with(metric: Metric) -> &'static [Metric] {
    match metric {
        Metric::CaptureRecording => &[Metric::CaptureRecordingTime],
        Metric::AppearanceWallpaperIntros => &[Metric::WindowsAnimations],
        Metric::AppsInstalled => &[Metric::DockPinned],
        // The same in one word, for the diagnostic report.
        Metric::SystemChannels => &[Metric::SystemChannel],
        // Of the buttons on its page.
        Metric::PowerProfile => &[Metric::IdleSuspend, Metric::PowerHibernation, Metric::PowerFirmwareSettings],
        Metric::CaptureRecordingSound => &[Metric::AudioMicrophoneMuted, Metric::AudioMicrophoneVolume],
        _ if for_touchpads(metric) => &[Metric::InputDevices],
        _ => &[],
    }
}

fn for_touchpads(metric: Metric) -> bool {
    use Metric as M;
    matches!(
        metric,
        M::InputTouchpadNaturalScroll
            | M::InputTapToClick
            | M::InputDisableWhileTyping
            | M::InputTouchpadScrollFactor
            | M::WorkspacesSwipe
    )
}

const NO_TOUCHPAD: &str = "no touchpad";

/// What this machine doesn't have, for a setting that is there all the same. It says so only once
/// that is known.
pub fn lacks(s: &AppState, metric: Metric) -> Option<&'static str> {
    use Metric as M;
    let none = || {
        // Until the devices are read, it is as it was the last time.
        if s.metrics.get(M::InputDevices).state == State::Pending {
            return s.prefs.missing.get(metric.name()).is_some_and(|why| why == NO_TOUCHPAD);
        }
        // An old list will do, or all would move when atmosd goes.
        matches!(s.metrics.get(M::InputDevices).state, State::Ok | State::Stale)
            && !s.metrics.table::<InputDevicesRow>().iter().any(|device| device.kind == "Touchpad")
    };
    (for_touchpads(metric) && none()).then_some(NO_TOUCHPAD)
}

/// Why this machine doesn't have what a search found, as far as that is known: of pages that aren't open it is
/// what they said the last time.
pub fn missing_here(s: &AppState, found: &Found) -> Option<String> {
    let key = found.key.as_deref().filter(|_| found.thing.is_none())?;
    let metric = Metric::from_name(key.strip_prefix("chart ").unwrap_or(key))?;
    let now = s.metrics.get(metric);
    // Of a touchpad one page has told it for all of them.
    let untouched = || {
        let devices = s.metrics.get(Metric::InputDevices).state;
        devices == State::Pending && s.prefs.missing.values().any(|why| why == NO_TOUCHPAD)
    };
    let missing = |metric: Metric| s.prefs.missing.get(metric.name()).cloned();
    // Without a battery there is no charging it. Other pages tell of the battery before the one with the limit is open.
    let uncharged = || {
        let battery = s.metrics.get(Metric::BatteryCharge);
        match battery.state {
            State::Unavailable => battery.reason.clone(),
            State::Pending => missing(Metric::BatteryCharge),
            _ => None,
        }
    };
    let why = match now.state {
        _ if lacks(s, metric).is_some() || for_touchpads(metric) && untouched() => Some(NO_TOUCHPAD.into()),
        State::Pending if metric == Metric::BatteryChargeLimit => missing(metric).or_else(uncharged),
        State::Pending => missing(metric),
        State::Unavailable => now.reason.clone(),
        _ => None,
    };
    why.map(|why| absent(&why))
}

/// Whether a setting is in a list instead, for each of several that have it.
pub fn is_apart(s: &AppState, metric: Metric) -> bool {
    if metric != Metric::DisplaysBrightness {
        return false;
    }
    if s.metrics.get(Metric::DisplaysConnected).state == State::Pending {
        return had_several_displays(s);
    }
    s.metrics.table::<DisplaysConnectedRow>().iter().filter(|r| r.on).count() > 1
}

/// Whether there were several displays the last time, for the room that their page keeps for them.
pub fn had_several_displays(s: &AppState) -> bool {
    let key = crate::ui::page::room_key(Hub::Displays, "list displays.connected");
    s.prefs.lists.get(&key).is_some_and(|room| room.rows > 1)
}

/// Whether a button has no use on this machine, so that it is left out: one display alone needs no telling apart.
pub fn is_needless(s: &AppState, action: Action) -> bool {
    match action {
        Action::DisplaysIdentify => has_one_display(s),
        // Without the program for it, no disk can be looked at.
        Action::DisksShowUsage => {
            s.metrics.get(Metric::DisksMounted).state == State::Ok
                && !s.metrics.table::<DisksMountedRow>().iter().any(|disk| disk.explorable == Some(true))
        }
        _ => false,
    }
}

/// Whether there is one display alone, or was the last time.
fn has_one_display(s: &AppState) -> bool {
    match s.metrics.get(Metric::DisplaysConnected).state {
        State::Pending => !had_several_displays(s),
        // Those that are off count too, as they do for the room that is kept.
        _ => s.metrics.table::<DisplaysConnectedRow>().len() == 1,
    }
}

/// Whether there are too few shortcuts to search through.
fn few_shortcuts(s: &AppState) -> bool {
    let now = s.metrics.get(Metric::KeysShortcuts);
    if now.state == State::Pending {
        // As many as there were the last time. The search has a row, too.
        let key = crate::ui::page::room_key(Hub::Keybindings, "list keys.shortcuts");
        return s.prefs.lists.get(&key).is_some_and(|room| room.rows <= SEARCHED + 1);
    }
    // Two for the same are one row, so that only among a few they have to be counted.
    now.rows.len() <= SEARCHED || now.rows.len() <= 2 * SEARCHED && super::lists::shortcuts(s).len() <= SEARCHED
}

/// Whether Caps Lock is the Compose key, by itself or with Shift.
fn composes(s: &AppState) -> bool {
    // Until it is known, as Omarchy has it.
    s.metrics.get(Metric::InputCapsLock).text().is_none_or(|does| does == "omarchy")
}

/// Whether a note has nothing to be about, so that it is left out: a single app of the dock can't be moved, and
/// among several displays a workspace needs one before it can be kept open.
pub fn is_idle(s: &AppState, note: &str) -> bool {
    match note {
        MOVE_APPS => {}
        BY_KEYS => return few_shortcuts(s),
        COMPOSE => return !composes(s),
        NO_COMPOSE => return composes(s),
        KEEP_OPEN => return !has_one_display(s),
        KEEP_OPEN_ON => return has_one_display(s),
        _ => return false,
    }
    match s.metrics.get(Metric::DockPinned).state {
        State::Pending => {
            // As many as there were the last time, below the row that adds one.
            let key = crate::ui::page::room_key(Hub::Bar, "list dock.pinned");
            s.prefs.lists.get(&key).is_some_and(|room| room.rows < 3)
        }
        _ => s.docked().len() < 2,
    }
}

/// What is to be known of a setting on a machine like this one, in place of what is said on others.
pub fn told_here(s: &AppState, metric: Metric) -> Option<&'static str> {
    let battery = || match s.metrics.get(Metric::BatteryCharge).state {
        // As it was the last time.
        State::Pending => !s.prefs.missing.contains_key(Metric::BatteryCharge.name()),
        state => state != State::Unavailable,
    };
    // Omarchy changes to the other one as the machine is plugged in or unplugged.
    (metric == Metric::PowerProfile && battery()).then_some("Remembered separately for battery and wall power.")
}

/// Why the value of a setting isn't what counts now, which its row says in place of what it is for.
pub fn moot(s: &AppState, metric: Metric) -> Option<&'static str> {
    if metric == Metric::CaptureRecordingSound {
        return unheard(s);
    }
    if metric == Metric::SecurityDriveEncryption {
        let unlocks = s.metrics.text(Metric::SecurityPasswordlessStart).is_some_and(|now| now != "Off");
        return unlocks.then_some("Doesn't protect your files while the machine starts without a password.");
    }
    if metric == Metric::AppearanceWallpaperIntros {
        let still = s.metrics.flag(Metric::WindowsAnimations) == Some(false);
        return still.then_some("Not played while Animations is off on the Windows page.");
    }
    // Not its position: what is opened with a shortcut still appears on that side.
    let of_bar = matches!(
        metric,
        Metric::BarBackground
            | Metric::BarHeight
            | Metric::BarWidth
            | Metric::BarClock
            | Metric::BarClockSide
            | Metric::BarWeekStart
    );
    if of_bar {
        let upright = s.metrics.text(Metric::BarPosition).map(|at| matches!(at, "left" | "right"));
        let hidden = s.metrics.flag(Metric::BarVisible) == Some(false);
        return match metric {
            Metric::BarClock if upright == Some(true) => Some("Only used when the bar is at the top or bottom."),
            Metric::BarClockSide if upright == Some(false) => Some("Only used when the bar is on the left or right."),
            _ if hidden => Some("Not visible while the bar is hidden."),
            Metric::BarBackground => unblurred(s, metric),
            _ => None,
        };
    }
    if metric == Metric::WindowsCorners {
        let removed = s.metrics.flag(Metric::WindowsNoGaps) == Some(true);
        return removed.then_some("Always sharp while gaps and borders are removed.");
    }
    if metric == Metric::WindowsSingleSquare {
        let floating = s.metrics.text(Metric::WindowsLayout) == Some("floating");
        return floating.then_some("Not used while the tiling layout is Floating.");
    }
    if matches!(metric, Metric::DockPosition | Metric::DockBackground) {
        let off = s.metrics.text(Metric::DockVisibility) == Some("off");
        return if off { Some("Not used while the dock is never shown.") } else { unblurred(s, metric) };
    }
    if metric == Metric::WindowsTransparency {
        return unblurred(s, metric);
    }
    // Who set a time for the lock has to know that the screen isn't locked.
    let timed = matches!(metric, Metric::IdleDim | Metric::IdleScreensaver | Metric::IdleLock | Metric::IdleSuspend);
    if timed && s.metrics.flag(Metric::IdleStayAwake) == Some(true) {
        return Some("Has no effect while Stay awake is turned on.");
    }
    let fixed = matches!(metric, Metric::TweaksDirtyRatio | Metric::TweaksDirtyBackground)
        && s.metrics.number(metric) == Some(0.0);
    too_late(s, metric).or(fixed.then_some("Currently a fixed size. Changing this sets a percentage of memory."))
}

/// Why what is chosen to look like glass is only see-through.
fn unblurred(s: &AppState, metric: Metric) -> Option<&'static str> {
    // The dock is glassy by itself, too.
    let glassy = matches!(s.metrics.text(metric), Some("glassy" | "auto"));
    if !glassy || s.metrics.flag(Metric::WindowsBlur) != Some(false) {
        return None;
    }
    Some(match metric {
        Metric::WindowsTransparency => "Glassy doesn't blur while Blur is turned off.",
        _ => "Glassy doesn't blur while Blur is off on the Windows page.",
    })
}

/// Whether a setting isn't there because this machine has nothing that it is for.
fn has_no(s: &AppState, metric: Metric, what: &str) -> bool {
    s.metrics.get(metric).reason.as_deref().and_then(|why| why.strip_prefix("no ")) == Some(what)
}

/// Why the microphone won't be heard in recordings that are to have it.
fn unheard(s: &AppState) -> Option<&'static str> {
    if !matches!(s.metrics.text(Metric::CaptureRecordingSound), Some("microphone" | "both")) {
        return None;
    }
    if has_no(s, Metric::AudioMicrophoneMuted, "microphone") {
        return Some("No microphone is connected.");
    }
    if s.metrics.flag(Metric::AudioMicrophoneMuted) == Some(true) {
        return Some("Your microphone is muted on the Sound page.");
    }
    let silent = s.metrics.number(Metric::AudioMicrophoneVolume) == Some(0.0);
    silent.then_some("Your microphone volume is 0% on the Sound page.")
}

/// Why something never happens, for a time after which something else has long ended the wait:
/// Omarchy shows no screensaver on a locked screen.
fn too_late(s: &AppState, metric: Metric) -> Option<&'static str> {
    // Zero is never.
    let time = |of| s.metrics.number(of).filter(|v| *v > 0.0);
    let own = time(metric)?;
    let before = |other| time(other).is_some_and(|v| v < own);
    match metric {
        Metric::IdleScreensaver if before(Metric::IdleLock) => Some("Never starts, because the screen locks first."),
        Metric::IdleScreensaver if before(Metric::IdleSuspend) => {
            Some("Never starts, because the machine suspends first.")
        }
        Metric::IdleDim if before(Metric::IdleSuspend) => Some("Never dims, because the machine suspends first."),
        _ => None,
    }
}

/// Why a level has no effect as others are now, though it can be set for later. This is for who can't
/// see that its slider is gray: on the page the reason is right beside it.
pub fn rests(s: &AppState, metric: Metric) -> Option<&'static str> {
    let on = |other| s.metrics.flag(other) == Some(true);
    match metric {
        Metric::AudioVolume if on(Metric::AudioMuted) => Some("Muted."),
        Metric::AudioMicrophoneVolume if on(Metric::AudioMicrophoneMuted) => Some("Muted."),
        // These the page tells.
        _ => moot(s, metric).map(|_| ""),
    }
}

/// Why this machine can't suspend or hibernate, by what atmosd says of the one or the other.
fn sleepless(s: &AppState, metric: Metric) -> &'static str {
    match s.metrics.get(metric).reason.as_deref() {
        Some("hibernation is not set up") => "Set up hibernation first.",
        Some("the kernel doesn't allow hibernation") => "The kernel doesn't allow this.",
        Some("this machine can't sleep") => "This machine can't sleep.",
        _ => "Omarchy has turned sleep off on this machine.",
    }
}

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

/// Whether a table can have no rows now, whatever there is. The button above it, which looks for them, says
/// what to turn on first.
pub fn is_moot(s: &AppState, table: Metric) -> bool {
    let off = |radio| s.metrics.flag(radio) == Some(false);
    match table {
        Metric::NetworkWifiNetworks => off(Metric::NetworkWifi),
        Metric::BluetoothNearby => off(Metric::BluetoothPowered),
        _ => false,
    }
}

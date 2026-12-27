//! What a setting waits for, what it lacks, and when it has no effect.

mod absent;
mod actions;

pub use absent::{had_several_displays, is_apart, is_idle, is_moot, is_needless, lacks, missing_here};
pub use actions::{action_waits_for, instead, starts};

use crate::hub::Hub;
use crate::metrics::{Metric, State};
use crate::state::AppState;
use absent::{for_touchpads, has_no};

/// What to do first, for a setting that has no effect as others are now.
pub fn waits_for(s: &AppState, metric: Metric) -> Option<&'static str> {
    let upright = || s.metrics.text(Metric::BarPosition).map(|at| matches!(at, "left" | "right"));
    match metric {
        Metric::WindowsBlurSize | Metric::WindowsBlurStyle if s.metrics.flag(Metric::WindowsBlur) == Some(false) => {
            Some("Turn on Blur to change this.")
        }
        Metric::WindowsWobble | Metric::WindowsMotionBlur
            if s.metrics.flag(Metric::WindowsAnimations) == Some(false) =>
        {
            Some("Turn on Animations to change this.")
        }
        Metric::InputScrollButton
            if s.metrics.text(Metric::InputScrollMethod).is_some_and(|with| with != "on_button_down") =>
        {
            Some("Only used when you scroll while a button is held.")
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

/// What is to be known of a setting on a machine like this one, in place of what is said on others.
pub fn told_here(s: &AppState, metric: Metric) -> Option<&'static str> {
    if metric == Metric::GraphicsDesktopCard {
        // There is nothing to change with a single card. Until that is known, it is as the last time.
        let had = || {
            let page = crate::ui::page::room_key(Hub::Graphics, "list graphics.controls");
            s.memory.lists.contains_key(&page) && !s.memory.missing.contains_key(metric.name())
        };
        let several = match s.metrics.get(metric).state {
            State::Pending => had(),
            state => state != State::Unavailable,
        };
        return several.then_some("Changes apply after you log in again.");
    }
    let battery = || match s.metrics.get(Metric::BatteryCharge).state {
        // As it was the last time.
        State::Pending => !s.memory.missing.contains_key(Metric::BatteryCharge.name()),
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

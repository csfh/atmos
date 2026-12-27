//! What this machine doesn't have, and what is left out for it.

use crate::hub::Hub;
use crate::metrics::{Action, DisksMountedRow, DisplaysConnectedRow, InputDevicesRow, Metric, State};
use crate::pages::hubs::{BY_KEYS, COMPOSE, KEEP_OPEN, KEEP_OPEN_ON, MOVE_APPS, NO_COMPOSE};
use crate::pages::{Found, SEARCHED, absent};
use crate::state::AppState;

pub(super) fn for_touchpads(metric: Metric) -> bool {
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
            return s.memory.missing.get(metric.name()).is_some_and(|why| why == NO_TOUCHPAD);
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
        devices == State::Pending && s.memory.missing.values().any(|why| why == NO_TOUCHPAD)
    };
    let missing = |metric: Metric| s.memory.missing.get(metric.name()).cloned();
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
    s.memory.lists.get(&key).is_some_and(|room| room.rows > 1)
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
        return s.memory.lists.get(&key).is_some_and(|room| room.rows <= SEARCHED + 1);
    }
    // Two for the same are one row, so that only among a few they have to be counted.
    now.rows.len() <= SEARCHED || now.rows.len() <= 2 * SEARCHED && crate::pages::lists::shortcuts(s).len() <= SEARCHED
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
            s.memory.lists.get(&key).is_some_and(|room| room.rows < 3)
        }
        _ => s.docked().len() < 2,
    }
}

/// Whether a setting isn't there because this machine has nothing that it is for.
pub(super) fn has_no(s: &AppState, metric: Metric, what: &str) -> bool {
    s.metrics.get(metric).reason.as_deref().and_then(|why| why.strip_prefix("no ")) == Some(what)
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

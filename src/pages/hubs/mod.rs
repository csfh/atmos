//! The pages, in a file for each group of the sidebar.

/// A page: its name here, and its sections, each with a title and what is in it.
macro_rules! page {
    ($name:ident $($title:literal [$($item:expr),* $(,)?])*) => {
        pub(super) static $name: &[$crate::pages::Section] = &[$($crate::pages::Section { title: $title, items: &[$($item),*] }),*];
    };
}

mod admin;
mod apps;
mod device;
mod input;
mod look;
mod overview;

use super::Section;
use crate::hub::Hub;
use admin::{ACCOUNTS, CHANGES, DIAGNOSTICS, OMAFILE, SECURITY, SERVICES, SYSTEM, TWEAKS};
use apps::{AGENTIC, APPLICATIONS, DEFAULTS, ENVIRONMENT, HOOKS, SOFTWARE};
use device::{BLUETOOTH, CAMERA, CAPTURE, DISKS, DRIVERS, FILM, GRAPHICS, HARDWARE, IDLE, NETWORK, POWER, SOUND};
use input::{ACCESSIBILITY, INPUT, KEYBINDINGS};
use look::{APPEARANCE, BAR, DISPLAYS, NOTIFICATIONS, PROFILES, WINDOWS, WORKSPACES};
use overview::{FAVORITES, HOME, MONITOR, SENTINEL};

pub fn of(hub: Hub) -> &'static [Section] {
    match hub {
        Hub::Home => HOME,
        Hub::Monitor => MONITOR,
        Hub::Sentinel => SENTINEL,
        Hub::Favorites => FAVORITES,
        Hub::Appearance => APPEARANCE,
        Hub::Displays => DISPLAYS,
        Hub::Windows => WINDOWS,
        Hub::Workspaces => WORKSPACES,
        Hub::Bar => BAR,
        Hub::Notifications => NOTIFICATIONS,
        Hub::Profiles => PROFILES,
        Hub::Input => INPUT,
        Hub::Keybindings => KEYBINDINGS,
        Hub::Accessibility => ACCESSIBILITY,
        Hub::Sound => SOUND,
        Hub::Film => FILM,
        Hub::Camera => CAMERA,
        Hub::Capture => CAPTURE,
        Hub::Hardware => HARDWARE,
        Hub::Graphics => GRAPHICS,
        Hub::Drivers => DRIVERS,
        Hub::Disks => DISKS,
        Hub::Network => NETWORK,
        Hub::Bluetooth => BLUETOOTH,
        Hub::Power => POWER,
        Hub::Idle => IDLE,
        Hub::Defaults => DEFAULTS,
        Hub::Agentic => AGENTIC,
        Hub::Applications => APPLICATIONS,
        Hub::Software => SOFTWARE,
        Hub::Hooks => HOOKS,
        Hub::Environment => ENVIRONMENT,
        Hub::System => SYSTEM,
        Hub::Tweaks => TWEAKS,
        Hub::Omafile => OMAFILE,
        Hub::Accounts => ACCOUNTS,
        Hub::Security => SECURITY,
        Hub::Services => SERVICES,
        Hub::Diagnostics => DIAGNOSTICS,
        Hub::Changes => CHANGES,
    }
}

/// Only shown where there are several.
pub const MOVE_APPS: &str = "Drag an app by its icon to move it.";

/// How to type a sequence, with a Compose key and without one.
pub const COMPOSE: &str = "Press the Compose key first, and then the keys shown, one after another.";
pub const NO_COMPOSE: &str = "If you have no Compose key yet, choose it for the Caps Lock key above.";

/// Only shown where the list has a search.
pub const BY_KEYS: &str = "To see what a key combination does, search for its keys, such as Super + W.";

/// What it is to keep a workspace open: with one display, and with several, where it needs one of them for that.
pub const KEEP_OPEN: &str = "A workspace that is kept open stays there even when it is empty.";
pub const KEEP_OPEN_ON: &str = "Choose a display for a workspace to keep it open even when it is empty.";

/// What to know before a session ends.
const CLOSES: &str = "Your programs will be closed. Unsaved work may be lost.";

//! What makes Atmos show up in the launcher.

use std::path::Path;

use crate::paths::APP_ID;

/// What Atmos is found by in the launcher, besides its name: what somebody types there who wants to change it.
/// Omarchy's finds a part of a word, too, and nothing else that is said of an app here.
pub(super) const KEYWORDS: [&str; 35] = [
    "omarchy",
    "settings",
    "preferences",
    "control panel",
    "wifi",
    "wi-fi",
    "network",
    "vpn",
    "bluetooth",
    "sound",
    "volume",
    "microphone",
    "display",
    "resolution",
    "brightness",
    "night light",
    "dark mode",
    "theme",
    "wallpaper",
    "font",
    "mouse",
    "touchpad",
    "keyboard",
    "shortcuts",
    "notifications",
    "power",
    "battery",
    "lock screen",
    "disk space",
    "updates",
    "packages",
    "startup apps",
    "firewall",
    "password",
    "timezone",
];

pub(super) fn desktop_entry(name: &str, atmos: &Path) -> String {
    let shown = if name == "atmos" { "Atmos".to_string() } else { format!("Atmos ({name})") };
    let (path, keywords) = (atmos.display(), KEYWORDS.join(";"));
    format!(
        "[Desktop Entry]
Type=Application
Name={shown}
GenericName=Settings
Comment=Preferences for Omarchy
Exec=\"{path}\"
TryExec={path}
Icon=preferences-system
Terminal=false
Categories=Settings;DesktopSettings;
Keywords={keywords};
StartupNotify=true
StartupWMClass={APP_ID}
"
    )
}

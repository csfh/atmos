//! What the account of the user may do.

use crate::metrics::Metric;
use crate::pages::Entry;
use crate::state::AppState;

/// The groups of the account, each with what it allows, as their names alone say little.
pub fn groups(s: &AppState) -> Vec<Entry> {
    let own = s.metrics.text(Metric::AccountsUser);
    let all = s.metrics.text(Metric::AccountsGroups).unwrap_or_default();
    let entry = |name: &str| {
        let about = if own == Some(name) { "Your own group, for the files you create." } else { allows(name) };
        Entry::new(name, name).detail(about)
    };
    all.split(", ").filter(|name| !name.is_empty()).map(entry).collect()
}

/// What Arch Linux and its packages let the members of a group do.
fn allows(group: &str) -> &'static str {
    match group {
        "wheel" => "Can make changes as an administrator.",
        "docker" => "Can control Docker, which gives full access to this machine.",
        "libvirt" => "Can manage virtual machines.",
        "kvm" => "Can run virtual machines at full speed.",
        "input" => "Can read all keyboards, mice, and game controllers.",
        "video" => "Can use cameras and other video devices.",
        "render" => "Can use graphics cards for drawing and computing.",
        "audio" => "Can use sound devices directly.",
        "gamemode" => "Can give games a higher priority with GameMode.",
        "disk" => "Can read and change everything on all drives.",
        "storage" => "Can use tape drives and similar storage directly.",
        "optical" => "Can use CD and DVD drives.",
        "lp" => "Can use printers directly.",
        "uucp" => "Can use serial ports.",
        "i2c" => "Can use the I²C bus, such as for the brightness of displays.",
        "adm" | "systemd-journal" => "Can read the logs of the whole system.",
        "wireshark" => "Can record network traffic.",
        _ => "",
    }
}

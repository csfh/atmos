//! Input devices and shortcuts.

use super::entries;
use crate::metrics::{InputDevicesRow, KeysShortcutsRow};
use crate::pages::{Entry, Mark};
use crate::state::AppState;

pub fn devices(s: &AppState) -> Vec<Entry> {
    entries(s, |r: InputDevicesRow| Entry::new(r.id, r.name).value(r.kind.clone()).mark(Mark::Device(r.kind)))
}

pub fn own_shortcuts(_: &AppState) -> Vec<Entry> {
    let entry = |does: &str, keys: &str| Entry::new(keys, does).keys(keys);
    vec![
        entry("Search settings", "/"),
        entry("Search the list on the page", "Ctrl + F"),
        entry("Next page", "Ctrl + J"),
        entry("Previous page", "Ctrl + K"),
        entry("Back", "Alt + Left"),
        entry("Forward", "Alt + Right"),
        entry("Show keyboard shortcuts", "Ctrl + /"),
        entry("Keep a change that needs confirming", "Ctrl + Enter"),
        entry("Undo the last change", "Ctrl + Z"),
        entry("Redo the last change", "Ctrl + Shift + Z"),
        entry("Move a slider ten steps", "Shift + Left").keys("Shift + Right"),
        entry("Type a value on a slider", "Enter"),
        entry("Close, or clear the search", "Esc"),
    ]
}

/// What is printed on a key, or drawn there, for a name of Linux's.
fn key_name(key: &str) -> &str {
    match key {
        "AudioRaiseVolume" => "Volume up",
        "AudioLowerVolume" => "Volume down",
        "AudioMute" => "Mute",
        "AudioMicMute" => "Microphone mute",
        "AudioPlay" => "Play",
        "AudioPause" => "Pause",
        "AudioNext" => "Next track",
        "AudioPrev" => "Previous track",
        "MonBrightnessUp" => "Brightness up",
        "MonBrightnessDown" => "Brightness down",
        "KbdBrightnessUp" => "Keyboard light up",
        "KbdBrightnessDown" => "Keyboard light down",
        "KbdLightOnOff" => "Keyboard light",
        "PowerOff" => "Power",
        "Alt_L" => "Left Alt",
        "Alt_R" => "Right Alt",
        "Control_L" => "Left Ctrl",
        "Control_R" => "Right Ctrl",
        "Shift_L" => "Left Shift",
        "Shift_R" => "Right Shift",
        "Super_L" => "Left Super",
        "Super_R" => "Right Super",
        other => other,
    }
}

pub fn shortcuts(s: &AppState) -> Vec<Entry> {
    entries(s, |r: KeysShortcutsRow| {
        let keys: Vec<_> = r.keys.split(" + ").map(key_name).collect();
        let also = if r.also.is_empty() { String::new() } else { format!("Also: {}", r.also) };
        Entry::new(r.id, r.does).detail(also).keys(keys.join(" + "))
    })
}

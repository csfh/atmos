//! What somebody prefers of all apps, from the settings that GNOME has for that.

use std::process::{Child, Command, Stdio};

/// Whether nothing is to move, and whether things are to stand out more. None where that isn't known.
pub(super) fn preferences() -> [Option<bool>; 2] {
    let animations = ask("org.gnome.desktop.interface", "enable-animations");
    let contrast = ask("org.gnome.desktop.a11y.interface", "high-contrast");
    [answer(animations).map(|on| !on), answer(contrast)]
}

fn ask(schema: &str, key: &str) -> Option<Child> {
    let mut gsettings = Command::new("gsettings");
    gsettings.args(["get", schema, key]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
}

fn answer(asked: Option<Child>) -> Option<bool> {
    let said = asked?.wait_with_output().ok()?.stdout;
    str::from_utf8(&said).ok()?.trim().parse().ok()
}

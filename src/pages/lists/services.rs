//! The services of systemd.

use super::overview::CLOSES_ALL;
use super::{described, joined};
use crate::metrics::{Action, Call, ServicesSystemRow, ServicesUserRow};
use crate::pages::{Button, Entry};
use crate::phrases::raised;
use crate::state::AppState;

/// The name of a service without what systemd adds to it: `app-print\x2dapplet@autostart.service`
/// is `print-applet`, `app-com.mitchellh.ghostty.service` is `com.mitchellh.ghostty`, and `dbus-:1.39-org.a11y.atspi.Registry@0.service`, with the numbers that it was
/// started for, is `org.a11y.atspi.Registry`.
pub(super) fn service_title(name: &str) -> String {
    let name = name.trim_end_matches(".service");
    let called = |bus: &str| Some(bus.split_once('-')?.1.rsplit_once('@')?.0.to_string());
    if let Some(name) = name.strip_prefix("dbus-:").and_then(called) {
        return name;
    }
    let name = match (name.strip_suffix("@autostart"), name.strip_prefix("app-")) {
        (Some(app), _) => app.strip_prefix("app-").unwrap_or(app),
        // An app's own name for itself has dots, and what else begins so may just be called that.
        (None, Some(app)) if app.contains('.') => app,
        _ => name,
    };
    let mut parts = name.split("\\x");
    let mut title = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let code = part.get(..2).and_then(|hex| u8::from_str_radix(hex, 16).ok()).filter(u8::is_ascii_graphic);
        match code {
            Some(code) => title.extend([char::from(code)].into_iter().chain(part[2..].chars())),
            None => title.extend(["\\x", part]),
        }
    }
    title
}

/// `Virtual filesystem service - disk device monitor` with what tells it from others in front, as the end is left
/// out where there is little room.
pub(super) fn telling_first(about: &str) -> String {
    match about.split_once(" - ") {
        Some((kind, own)) if !own.trim().is_empty() => joined(&[&raised(own.trim()), kind.trim()]),
        _ => about.into(),
    }
}

/// What a service says about itself besides its name. For some that is all they say, and others begin with
/// it: `[limine-snapper-sync.service] automatically synchronizes`, of which a narrow row shows no more.
pub(super) fn service_about(name: &str, about: &str) -> String {
    let bare = |text: &str| text.trim_end_matches(".service").to_string();
    if bare(about) == bare(name) {
        return String::new();
    }
    let rest = about.strip_prefix('[').and_then(|text| text.split_once(']'));
    match rest.filter(|(own, _)| bare(own) == bare(name)) {
        Some((_, rest)) => described("", rest.trim_start_matches([':', '-', ' '])),
        None => described(&bare(name), about),
    }
}

/// What a service is doing, for which systemd has words of its own.
pub(super) fn doing(state: &str) -> String {
    match state {
        "dead" => "Not running".into(),
        // It had one thing to do, and did it.
        "exited" => "Finished".into(),
        "auto-restart" => "Restarting".into(),
        start if start.starts_with("start") => "Starting".into(),
        stop if stop.starts_with("stop") => "Stopping".into(),
        other => crate::pages::titled(other),
    }
}

/// Those that show the login screen.
const LOGIN: &[&str] = &["greetd.", "sddm.", "gdm.", "lightdm.", "ly."];

fn is(name: &str, all: &[&str]) -> bool {
    all.iter().any(|begins| name.starts_with(begins))
}

/// What programs talk to each other through.
pub(super) const NEEDED: &str =
    "Most programs need this service, and may not work again until you restart the machine.";

/// What else ends with a service, where that is more than anybody would think. It does so too when the service is
/// started again at once.
fn ends_with(user: bool, name: &str) -> Option<&'static str> {
    // The desktop itself, what ends it with the login, and the login.
    let desktop: &[&str] = match user {
        true => &["wayland-wm@", "wayland-session-bindpid@"],
        false => &["user@", "user-runtime-dir@"],
    };
    match () {
        () if is(name, desktop) || !user && is(name, LOGIN) => Some(CLOSES_ALL),
        () if is(name, &["dbus-broker.", "dbus."]) => Some(NEEDED),
        // It can be told to leave them running, which hardly anybody does.
        () if !user && is(name, &["docker."]) => {
            Some("All running containers stop. Only those set to restart start again along with Docker.")
        }
        () => None,
    }
}

/// What starting a system service does, where that is more than anybody would think. systemd has services of its
/// own for the end of the machine, and they stand among all others.
fn starts_with(name: &str) -> Option<&'static str> {
    const ENDS: &[&str] =
        &["systemd-poweroff.", "systemd-halt.", "systemd-reboot.", "systemd-kexec.", "systemd-soft-reboot."];
    const SCREEN: &[&str] =
        &["rescue.", "emergency.", "initrd-", "plymouth-", "omarchy-splash-", "getty@", "console-getty."];
    match () {
        () if is(name, ENDS) => {
            Some("This shuts down or restarts the machine. Every program closes, and unsaved work is lost.")
        }
        () if is(name, SCREEN) || is(name, LOGIN) => Some(
            "This service is meant for when the machine starts or shuts down. It may take over the screen, so save your work first.",
        ),
        () => None,
    }
}

/// What can be done to a service.
const SERVED: &[Action] = &[
    Action::ServicesStart,
    Action::ServicesStop,
    Action::ServicesRestart,
    Action::ServicesEnable,
    Action::ServicesDisable,
    Action::ServicesLog,
];

/// What can be done about a service that failed: see what it said last, and start it again.
pub(super) fn mends(user: bool, name: &str) -> [Button; 2] {
    let call = |action| Call::new(action).with("name", name).with("user", user);
    let start = Button::run("Start", call(Action::ServicesStart));
    let start = match starts_with(name).filter(|_| !user) {
        Some(asked) => {
            Button { title: Some(format!("Start the system service {}?", service_title(name))), ..start.confirm(asked) }
        }
        None => start,
    };
    [Button::run("Log", call(Action::ServicesLog)), start]
}

pub(super) fn service(user: bool, r: ServicesSystemRow) -> Entry {
    let ServicesSystemRow { name, about, state, running, failed, at_start, can_enable } = r;
    let call = |action| Call::new(action).with("name", name.clone()).with("user", user);
    let title = service_title(&name);
    let about = telling_first(&service_about(&name, &about));
    let mut entry = Entry::new(name.clone(), title.clone()).detail(about).value(doing(&state)).alert(failed);
    // Some are there twice, once for the machine and once for the user, and end something else.
    let which = if user { "your service" } else { "the system service" };
    let asks = |verb: &str| Some(format!("{verb} {which} {title}?"));
    if !user {
        entry.apart = "system service".into();
    }
    // Atmos doesn't stop what it depends on.
    if user && name == "atmosd.service" {
        return entry;
    }
    entry.tells = Some((call(Action::ServicesStart), SERVED));
    // It ends each time it is started, so there is only an end to that.
    let looping = state == "auto-restart";
    let stop = || {
        let stop = Button::run("Stop", call(Action::ServicesStop));
        let asked = "Anything that depends on this service stops working until it is started again.";
        Button { title: asks("Stop"), ..stop.confirm(ends_with(user, &name).unwrap_or(asked)) }
    };
    let restart = || {
        let restart = Button::run("Restart", call(Action::ServicesRestart));
        match ends_with(user, &name) {
            Some(asked) => Button { title: asks("Restart"), ..restart.confirm(asked) },
            None => restart,
        }
    };
    // Its work is done, and what is left of it is for the end: one lets go of a driver, others of the swap or the
    // firewall. Starting it again does that first.
    let finished = running && state == "exited";
    if finished {
        const FIRST: &str = "Anything this service normally does at shutdown happens now";
        let button = |label: &str, action, title: Option<String>, asked: String| {
            let asked = ends_with(user, &name).map_or(asked, String::from);
            Button { title, ..Button::run(label, call(action)).confirm(asked) }
        };
        entry.asides.push(button("Stop", Action::ServicesStop, asks("Stop"), format!("{FIRST}.")));
        let again = Some(format!("Run {which} {title} again?"));
        let then = format!("{FIRST}. Then it starts again.");
        entry = entry.button(button("Run again", Action::ServicesRestart, again, then));
    }
    let [log, start] = mends(user, &name);
    if failed || looping {
        entry = entry.button(log);
    }
    let entry = match () {
        () if finished => entry,
        () if looping => entry.button(stop()),
        () if running => entry.button(restart()).button(stop()),
        () => entry.button(start),
    };
    if !can_enable {
        return entry;
    }
    // As for the apps, and apart from "Start", which is for now.
    let what = if user { "Starts at login" } else { "Starts at boot" };
    let flip = call(if at_start { Action::ServicesDisable } else { Action::ServicesEnable });
    // After the next start it is too late to turn it on again here. The switch may be on before its row says so.
    let asks = (!user && is(&name, LOGIN)).then(|| Button {
        title: Some(format!("Turn off “{what}” for {title}?")),
        ..Button::run("Turn off", call(Action::ServicesDisable)).confirm(
            "The next time the machine starts, you get a text login instead of the desktop. You can turn this on again until then.",
        )
    });
    entry.switch(what, at_start, flip).asks(asks)
}

pub fn user_services(s: &AppState) -> Vec<Entry> {
    // The two tables have the same columns.
    let same = |r: ServicesUserRow| {
        let ServicesUserRow { name, about, state, running, failed, at_start, can_enable } = r;
        ServicesSystemRow { name, about, state, running, failed, at_start, can_enable }
    };
    in_order(true, s.metrics.table().into_iter().map(same).collect())
}

pub fn system_services(s: &AppState) -> Vec<Entry> {
    in_order(false, s.metrics.table())
}

/// What failed comes first, and then what runs, each by the name that is shown. Their other order is that of
/// the names alone.
fn in_order(user: bool, mut all: Vec<ServicesSystemRow>) -> Vec<Entry> {
    all.sort_by_cached_key(|r| service_title(&r.name).to_lowercase());
    let mut all: Vec<_> = all.into_iter().enumerate().collect();
    all.sort_by_key(|(_, r)| (!r.failed, !r.running));
    all.into_iter().map(|(place, r)| Entry { weight: -(place as f64), ..service(user, r) }).collect()
}

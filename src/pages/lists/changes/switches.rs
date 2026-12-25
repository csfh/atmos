//! What the log says about something that is on or off.

use crate::metrics::{
    Action, AgentsInstalledRow, AppsInstalledRow, AppsStartupRow, BarWidgetsRow, Call, DiagnosticsCrashesRow,
    HooksScriptsRow,
};
use crate::pages::lists::apps::hook_title;
use crate::pages::lists::joined;
use crate::pages::lists::services::service_title;
use crate::state::AppState;

/// A service in the log, such as `sshd.service (system)`. An older Atmos didn't write down whose it was.
pub(super) fn served(text: &str) -> String {
    match text.rsplit_once(" (") {
        Some((name, "user)")) => joined(&[&service_title(name), "your service"]),
        Some((name, "system)")) => joined(&[&service_title(name), "system service"]),
        _ => service_title(text),
    }
}

/// What the log says about something that is on or off: `Firefox: Off`.
pub(super) struct Switched<'a> {
    action: Action,
    /// The name of an agent or a program, or the file of a hook.
    pub(super) what: &'a str,
    pub(super) on: bool,
}

impl Switched<'_> {
    pub(super) fn read<'a>(name: &str, text: &'a str) -> Option<Switched<'a>> {
        let action = Action::from_name(name)?;
        let (what, state) = text.rsplit_once(": ")?;
        let on = match state {
            "On" => true,
            "Off" => false,
            _ => return None,
        };
        // The file of a hook that is off has another name.
        let what = if action == Action::HooksSet { bare(what) } else { what };
        let known = [
            Action::AgentsConnect,
            Action::AppsSetStartup,
            Action::BarSetWidget,
            Action::DiagnosticsNotifyCrashes,
            Action::HooksSet,
        ];
        known.contains(&action).then_some(Switched { action, what, on })
    }

    /// What was done, for its title.
    pub(super) fn done(&self) -> &'static str {
        match (self.action, self.on) {
            (Action::AgentsConnect, true) => "Connected",
            (Action::AgentsConnect, false) => "Disconnected",
            (Action::AppsSetStartup, true) => "Starts at login",
            (Action::AppsSetStartup, false) => "No longer starts at login",
            (Action::BarSetWidget, true) => "Added to the bar",
            (Action::BarSetWidget, false) => "Removed from the bar",
            (Action::DiagnosticsNotifyCrashes, true) => "Crash notifications turned on",
            (Action::DiagnosticsNotifyCrashes, false) => "Crash notifications turned off",
            (_, true) => "Turned on",
            (_, false) => "Turned off",
        }
    }

    pub(super) fn title(&self) -> String {
        match self.action {
            Action::HooksSet => hook_title(self.what.rsplit('/').next().unwrap_or(self.what)),
            _ => self.what.into(),
        }
    }

    /// What switches it back, if it still is as it was switched, and it is clear which one it was.
    pub(super) fn back(&self, s: &AppState) -> Option<Call> {
        let to = !self.on;
        let one = |found: Vec<(String, bool)>| match &found[..] {
            [(id, on)] if *on == self.on => Some(id.clone()),
            _ => None,
        };
        let (name, id) = match self.action {
            Action::AgentsConnect => {
                let all = s.metrics.table::<AgentsInstalledRow>().into_iter();
                ("id", one(all.filter(|r| r.name == self.what && r.can_connect).map(|r| (r.id, r.connected)).collect()))
            }
            Action::AppsSetStartup => {
                let all = s.metrics.table::<AppsStartupRow>().into_iter();
                let found: Vec<_> = all.filter(|r| r.name == self.what).map(|r| (r.id, r.on)).collect();
                if !found.is_empty() {
                    ("id", one(found))
                } else {
                    // One that only Atmos has made start isn't listed there any more.
                    let all = s.metrics.table::<AppsInstalledRow>().into_iter();
                    ("id", one(all.filter(|r| r.name == self.what).map(|r| (r.id, r.at_login)).collect()))
                }
            }
            Action::BarSetWidget => {
                let all = s.metrics.table::<BarWidgetsRow>().into_iter();
                ("id", one(all.filter(|r| r.name == self.what).map(|r| (r.id, r.on)).collect()))
            }
            Action::DiagnosticsNotifyCrashes => {
                let all = s.metrics.table::<DiagnosticsCrashesRow>().into_iter();
                ("name", one(all.filter(|r| r.name == self.what).map(|r| (r.name, r.notify)).collect()))
            }
            _ => {
                let all = s.metrics.table::<HooksScriptsRow>().into_iter();
                ("path", one(all.filter(|r| bare(&r.path) == self.what).map(|r| (r.path, r.on)).collect()))
            }
        };
        Some(Call::new(self.action).with(name, id?).with("on", to))
    }
}

/// The file of a hook as it is when it is on.
pub(crate) fn bare(path: &str) -> &str {
    path.strip_suffix(".sample").unwrap_or(path)
}

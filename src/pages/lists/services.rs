//! The services of systemd.

use super::{described, joined};
use crate::metrics::{Action, Call, ServicesSystemRow, ServicesUserRow};
use crate::pages::{Button, Detail, Entry};
use crate::phrases::raised;
use crate::state::AppState;

/// `Virtual filesystem service - disk device monitor` with what tells it from others in front, as the end is left
/// out where there is little room.
pub(super) fn telling_first(about: &str) -> Detail {
    match about.split_once(" - ") {
        Some((kind, own)) if !own.trim().is_empty() => joined(&[&raised(own.trim()), kind.trim()]),
        _ => about.into(),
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
/// `starting` is what else happens then, where that is more than anybody would think.
pub(super) fn mends(user: bool, name: &str, title: &str, starting: Option<&str>) -> [Button; 2] {
    let call = |action| Call::new(action).with("name", name).with("user", user);
    let start = Button::run("Start", call(Action::ServicesStart));
    let start = match starting {
        Some(asked) => Button { title: Some(format!("Start the system service {title}?")), ..start.confirm(asked) },
        None => start,
    };
    [Button::run("Log", call(Action::ServicesLog)), start]
}

pub(super) fn service(user: bool, r: ServicesSystemRow) -> Entry {
    let ServicesSystemRow {
        name,
        title,
        about,
        state,
        running,
        failed,
        at_start,
        can_enable,
        stopping,
        starting,
        disabling,
    } = r;
    let call = |action| Call::new(action).with("name", name.clone()).with("user", user);
    let about = telling_first(&described(name.trim_end_matches(".service"), &about));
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
        Button { title: asks("Stop"), ..stop.confirm(stopping.as_deref().unwrap_or(asked)) }
    };
    let restart = || {
        let restart = Button::run("Restart", call(Action::ServicesRestart));
        match stopping.as_deref() {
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
            let asked = stopping.clone().unwrap_or(asked);
            Button { title, ..Button::run(label, call(action)).confirm(asked) }
        };
        entry.asides.push(button("Stop", Action::ServicesStop, asks("Stop"), format!("{FIRST}.")));
        let again = Some(format!("Run {which} {title} again?"));
        let then = format!("{FIRST}. Then it starts again.");
        entry = entry.button(button("Run again", Action::ServicesRestart, again, then));
    }
    let [log, start] = mends(user, &name, &title, starting.as_deref());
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
    // The switch may be on before its row says so.
    let asks = disabling.map(|asked| Button {
        title: Some(format!("Turn off “{what}” for {title}?")),
        ..Button::run("Turn off", call(Action::ServicesDisable)).confirm(asked)
    });
    entry.switch(what, at_start, flip).asks(asks)
}

pub fn user_services(s: &AppState) -> Vec<Entry> {
    // The two tables have the same columns.
    let same = |r: ServicesUserRow| {
        let ServicesUserRow {
            name,
            title,
            about,
            state,
            running,
            failed,
            at_start,
            can_enable,
            stopping,
            starting,
            disabling,
        } = r;
        ServicesSystemRow {
            name,
            title,
            about,
            state,
            running,
            failed,
            at_start,
            can_enable,
            stopping,
            starting,
            disabling,
        }
    };
    in_order(true, s.metrics.table().into_iter().map(same).collect())
}

pub fn system_services(s: &AppState) -> Vec<Entry> {
    in_order(false, s.metrics.table())
}

/// What failed comes first, and then what runs, each by the name that is shown. Their other order is that of
/// the names alone.
fn in_order(user: bool, mut all: Vec<ServicesSystemRow>) -> Vec<Entry> {
    all.sort_by_cached_key(|r| r.title.to_lowercase());
    let mut all: Vec<_> = all.into_iter().enumerate().collect();
    all.sort_by_key(|(_, r)| (!r.failed, !r.running));
    all.into_iter().map(|(place, r)| Entry { weight: -(place as f64), ..service(user, r) }).collect()
}

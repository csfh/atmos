//! What was changed, in the words of the pages, and what takes it back.

mod displays;
mod options;
mod steps;
mod switches;

use std::collections::BTreeMap;

pub use displays::{DisplayChanged, displays_back};
pub use options::{named, option_name};
pub(crate) use switches::bare;

use super::controls::{controls_of, told_of_control};
use super::look::{is_of_rate, told_of_display};
use super::overview::setting;
use super::{head, joined};
use crate::arrange;
use crate::hub::Hub;
use crate::metrics::{Action, AtmosChangesRow, Call, DisplaysConnectedRow, Metric, Unit};
use crate::pages::{Button, Does, Entry, Found, Mark, logged};
use crate::state::AppState;
use crate::ui::kit::capital;
use displays::OfDisplay;
use options::gone;
use steps::{TOLD, Tries, at_once, past, tried};
use switches::{Switched, served};

pub fn changes(s: &AppState) -> Vec<Entry> {
    let log = s.metrics.table::<AtmosChangesRow>();
    // What was chosen may be gone by now, as a headset that is unplugged.
    let mut called: BTreeMap<(String, String), String> = BTreeMap::new();
    for row in &log {
        for (value, name) in [(row.was.as_ref(), &row.was_called), (Some(&row.now), &row.now_called)] {
            if let Some((value, name)) = value.zip(name.as_ref()) {
                called.insert((row.name.clone(), value.clone()), name.clone());
            }
        }
    }
    let all = tried(at_once(log));
    let rows = || all.iter().map(|tries| &tries.row);
    // What each setting was changed to last. The latest is first.
    let mut last: BTreeMap<String, String> = BTreeMap::new();
    for row in rows().filter(|row| row.was.is_some()) {
        last.entry(row.name.clone()).or_insert_with(|| row.now.clone());
    }
    // A setting can be changed outside Atmos too, so what it is now says more than what it was changed to last.
    let is_so = |name: &str, text: &str| {
        let metric = Metric::from_name(name).filter(|metric| metric.writable());
        let reading = metric.and_then(|metric| Some((metric, s.metrics.get(metric).value()?)));
        match reading.and_then(|(metric, now)| Some((metric, now, logged(metric, text)?))) {
            Some((metric, now, then)) => metric.alike(now, &then),
            None => last.get(name).is_some_and(|last| last == text),
        }
    };
    // The same for each display. What was on trial and taken back is as it was before that.
    let mut shown: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    for row in rows() {
        if let Some((display, "taken back")) = row.now.rsplit_once(": ") {
            shown.entry((row.name.clone(), display.into())).or_insert(None);
        } else if let Some(change) = OfDisplay::read(&row.now) {
            let last = shown.entry((row.name.clone(), change.display.into()));
            last.or_insert_with(|| Some(change.now.into())).get_or_insert_with(|| change.was.into());
        }
    }
    // And of what is on or off.
    let mut states: BTreeMap<(String, String), bool> = BTreeMap::new();
    for row in rows() {
        if let Some(change) = Switched::read(&row.name, &row.now) {
            states.entry((row.name.clone(), change.what.into())).or_insert(change.on);
        }
    }
    let entry = |Tries { row: r, steps }: &Tries| {
        let metric = Metric::from_name(&r.name);
        let switched = Switched::read(&r.name, &r.now);
        let undone = |c: &Switched| states.get(&(r.name.clone(), c.what.into())) != Some(&c.on);
        let flipped = switched.as_ref().is_some_and(undone);
        let of_display = Action::from_name(&r.name).zip(OfDisplay::read(&r.now));
        let display_now = of_display
            .as_ref()
            .and_then(|(_, change)| shown.get(&(r.name.clone(), change.display.into())).and_then(Option::as_deref));
        let is_now = |value: fn(&OfDisplay) -> String| {
            of_display.as_ref().zip(display_now).is_some_and(|((_, change), now)| value(change) == now)
        };
        let as_before = is_now(|change| change.was.into());
        // To undo it would skip what came after it. That has to be undone first.
        let replaced = match display_now {
            Some(_) => !is_now(|change| change.now.into()),
            None => r.was.is_some() && !is_so(&r.name, &r.now),
        };
        let back = of_display.filter(|_| !as_before && !replaced).and_then(|(action, change)| change.back(s, action));
        let back = back.or_else(|| switched.as_ref().filter(|_| !flipped)?.back(s));
        let action = Action::from_name(&r.name);
        let control = action.and_then(controls_of).zip(told_of_control(&r.now));
        // atmosd knows best what it can take back, where the setting has no way back of its own here.
        let back = back.or_else(|| {
            let undoes = r.undo == Some(true) && r.was.is_none() && !flipped;
            undoes.then(|| Call::new(Action::AtmosUndo).with("id", &*r.id))
        });
        let title = match (&switched, Action::from_name(&r.name).and_then(crate::pages::deed)) {
            (Some(change), Some((hub, _))) => format!("{}: {}", hub.label(), change.done()),
            (None, Some((hub, _))) if is_of_rate(&r.now) => format!("{}: Refresh rate", hub.label()),
            _ => match &control {
                Some(((hub, _), (control, ..))) => format!("{}: {control}", hub.label()),
                None => setting(&r.name),
            },
        };
        let show = |text: &str| match metric.and_then(|m| Some((m, logged(m, text)?))) {
            Some((metric, value)) => {
                let offered = s.metrics.get(metric).options.iter().any(|option| option.value == text);
                let before = called.get(&(r.name.clone(), text.into())).filter(|_| !offered);
                before.cloned().unwrap_or_else(|| named(s, metric, &value))
            }
            None if control.is_some() => {
                control.as_ref().map(|(_, (_, device, change))| format!("{device}: {change}")).unwrap_or_default()
            }
            None if switched.is_some() => switched.as_ref().map(Switched::title).unwrap_or_default(),
            None if r.name.starts_with("services.") => served(text),
            None if r.name == Action::DisplaysArrange.name() => {
                let told = arrange::told_change(text, &s.metrics.table::<DisplaysConnectedRow>());
                told.unwrap_or_else(|| capital(text.strip_prefix("Displays: ").unwrap_or(text)))
            }
            None => told_of_display(&r.name, text),
        };
        let was = r.was.as_deref();
        let (many, nothing) = (steps.len() > 1, was == Some(&r.now));
        let detail = match was {
            Some(_) if nothing => format!("Back to {}", show(&r.now)),
            Some(was) => format!("{} → {}", show(was), show(&r.now)),
            None => show(&r.now),
        };
        let detail = if many { joined(&[&detail, &format!("{} changes", steps.len())]) } else { detail };
        // By its button here or in any other way. There is nothing more to take back then.
        let undone = as_before || flipped || was.is_some_and(|was| is_so(&r.name, was));
        let before = metric.filter(|m| m.writable()).and_then(|m| Some((m, logged(m, was?)?)));
        let lost = before.as_ref().is_some_and(|(metric, value)| gone(s, *metric, value));
        let detail = match () {
            () if nothing => detail,
            () if undone => joined(&[&detail, "undone"]),
            () if replaced => joined(&[&detail, "changed since"]),
            () if lost && !nothing => joined(&[&detail, "can't be undone"]),
            () => detail,
        };
        let deed = || Action::from_name(&r.name).and_then(crate::pages::deed).map(|(hub, _)| Found::page(hub));
        let home = metric.and_then(crate::pages::home_of).or_else(deed);
        let page = home.as_ref().map_or(Hub::Changes, |home| home.hub);
        let when = r.when.clone().unwrap_or_default();
        let exact = if many {
            let mut values = steps.iter().rev().chain([&r.now]).map(|value| show(value)).collect::<Vec<_>>();
            // Of very many, where it began and the latest.
            if values.len() > TOLD {
                values.splice(1..=values.len() - TOLD + 1, ["…".to_string()]);
            }
            [when, values.join(" → ")].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(": ")
        } else {
            when
        };
        let exact = if lost && !undone && !replaced && !nothing {
            // The menu has the wallpapers of one theme.
            let of_theme = metric == Some(Metric::AppearanceWallpaper);
            let why = if of_theme { "isn't in the current theme" } else { "is no longer available" };
            joined(&[&exact, &format!("{} {why}", show(was.unwrap_or_default()))])
        } else {
            exact
        };
        let entry =
            Entry::new(r.id.clone(), title).detail(detail).value(Unit::Moment.format(r.at)).mark(Mark::Page(page));
        let entry = Entry { leads: home.map(|home| (home, String::new())), exact, ..entry };
        if let Some(call) = back {
            return entry.button(Button::run("Undo", call));
        }
        match before.filter(|_| !undone && !replaced && !nothing && !lost) {
            Some((metric, value)) => entry.button(Button {
                label: "Undo".into(),
                does: Does::Set(metric, value),
                confirm: None,
                tells: String::new(),
                of: "",
                title: None,
                fields: Vec::new(),
                asks: None,
                danger: false,
            }),
            None => entry,
        }
    };
    let mut out: Vec<Entry> = all.iter().map(entry).collect();
    let mut groups: Vec<(usize, &str, &str)> = Vec::new();
    for (i, tries) in all.iter().enumerate() {
        let (name, title) = past(tries.row.at);
        if groups.last().is_none_or(|(_, last, _)| *last != name) {
            groups.push((i, name, title));
        }
    }
    head(&mut out, &groups);
    out
}

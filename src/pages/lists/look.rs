//! Displays, workspaces, profiles and reminders.

use std::rc::Rc;

use super::overview::setting;
use super::{entries, joined};
use crate::metrics::{
    Action, Call, DisplaysConnectedRow, Metric, NotificationsRemindersRow, Offered, ProfilesSavedRow, Unit,
    WorkspacesLayoutsRow, WorkspacesOpenRow, WorkspacesRulesRow,
};
use crate::pages::{Button, Entry, Pick, Slide};
use crate::state::{AppState, Lever};

pub fn displays(s: &AppState) -> Vec<Entry> {
    let mut all = s.metrics.table::<DisplaysConnectedRow>();
    // As they stand in the drawing above, with those that are off last.
    all.sort_by(|a, b| b.on.cmp(&a.on).then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y)));
    // One alone has its brightness further down, where it needs no name.
    let light = crate::pages::is_apart(s, Metric::DisplaysBrightness);
    let entry = |r: DisplaysConnectedRow| {
        let slide = light.then(|| Lever::of(Metric::DisplaysBrightness, &r.name));
        let slide = slide.map(|lever| Slide {
            label: "Brightness",
            value: s.level(&lever),
            lever,
            none: "Not reported by this display",
            mute: None,
        });
        let title = if r.title.is_empty() { r.name.clone() } else { r.title.clone() };
        let entry = Entry::new(r.name.clone(), title).detail(joined(&[&r.name, if r.on { "" } else { "Off" }]));
        if !r.on {
            return entry;
        }
        let entry = Entry { slide, ..entry };
        let pick = |label, now: String, options: Vec<Offered>, choose: fn(&str, &str) -> Call| {
            let display = r.name.clone();
            Pick { label, now, options, choose: Rc::new(move |value| choose(&display, value)), goes_back: false }
        };
        let set_mode =
            |display: &str, mode: &str| Call::new(Action::DisplaysSetMode).with("display", display).with("mode", mode);
        let words = |all: &str, name: fn(&str) -> String| all.split(' ').map(|v| Offered::new(v, name(v))).collect();
        entry
            .pick(pick("Resolution", r.mode.clone(), sizes(&r.mode, &r.modes), set_mode))
            .pick(pick("Refresh rate", r.mode.clone(), rates(&r.mode, &r.modes), set_mode))
            .pick(pick("Scale", format!("{}", r.scale), scales(&r), |display, scale| {
                Call::new(Action::DisplaysSetScale).with("display", display).with("scale", scale)
            }))
            .pick(pick(
                "Rotation",
                r.rotation,
                words("0 90 180 270", |v| if v == "0" { "None".into() } else { format!("{v}°") }),
                |display, rotation| {
                    Call::new(Action::DisplaysSetRotation).with("display", display).with("rotation", rotation)
                },
            ))
    };
    all.into_iter().map(entry).collect()
}

/// The size and the rate of `6016x3384@60`.
fn halves(mode: &str) -> (&str, &str) {
    mode.split_once('@').unwrap_or((mode, ""))
}

fn size_name(size: &str) -> String {
    size.replace('x', " × ")
}

/// `6016x3384@60` as `6016 × 3384 at 60 Hz`.
pub(super) fn mode_name(mode: &str) -> String {
    let (size, rate) = halves(mode);
    format!("{} at {rate} Hz", size_name(size))
}

/// Whether a change such as `Dell: 1920 × 1080 at 60 Hz → 1920 × 1080 at 50 Hz` leaves the size as it was.
pub fn is_of_rate(change: &str) -> bool {
    let Some((was, now)) = change.split_once(" → ") else { return false };
    let size = |mode: &str| mode.split_once(" at ").map(|(size, _)| size.to_string());
    size(now).is_some_and(|now| size(was).is_some_and(|was| was == now || was.ends_with(&format!(": {now}"))))
}

/// What the log says about a display, `Dell: 0° → 90°`, in the words of its menus. What stays as it was is
/// left out. `of` begins with the action.
pub fn told_of_display(of: &str, change: &str) -> String {
    let word = |value: &str| match value {
        "0°" if of.starts_with(Action::DisplaysSetRotation.name()) => "None".to_string(),
        mode if is_of_rate(change) => mode.rsplit(" at ").next().unwrap_or(mode).into(),
        _ => value.into(),
    };
    let told = change.rsplit_once(": ").and_then(|(display, values)| {
        let (was, now) = values.split_once(" → ")?;
        Some(format!("{display}: {} → {}", word(was), word(now)))
    });
    told.unwrap_or_else(|| change.into())
}

/// Each size that a display offers, once, as a television has a dozen rates for the same. Another one comes
/// with the rate that is nearest to the one now.
fn sizes(now: &str, modes: &str) -> Vec<Offered> {
    let rate = |mode: &str| halves(mode).1.parse::<f64>().unwrap_or(0.0);
    let far = |mode: &str| (rate(mode) - rate(now)).abs();
    let mut nearest: Vec<&str> = Vec::new();
    for mode in modes.split(' ') {
        match nearest.iter_mut().find(|had| halves(had).0 == halves(mode).0) {
            None => nearest.push(mode),
            Some(had) if far(mode) < far(had) => *had = mode,
            Some(_) => {}
        }
    }
    nearest.into_iter().map(|mode| Offered::new(mode, size_name(halves(mode).0))).collect()
}

/// The rates that a display has for the size it shows now.
fn rates(now: &str, modes: &str) -> Vec<Offered> {
    let same = modes.split(' ').filter(|mode| halves(mode).0 == halves(now).0);
    same.map(|mode| Offered::new(mode, format!("{} Hz", halves(mode).1))).collect()
}

/// The scales of a display, each with how much fits on it: as much as on one with so many pixels at 1×.
fn scales(r: &DisplaysConnectedRow) -> Vec<Offered> {
    let name = |scale: &str| match room(&r.mode, scale) {
        Some((w, h)) => {
            let (w, h) = if matches!(r.rotation.as_str(), "90" | "270") { (h, w) } else { (w, h) };
            format!("{scale}× ({}{w} × {h})", if scale == "1" { "" } else { "like " })
        }
        None => format!("{scale}×"),
    };
    r.scales.split(' ').map(|scale| Offered::new(scale, name(scale))).collect()
}

/// How large a mode is at a scale, in whole points. Hyprland takes scales in steps of 1/120 that leave no part
/// of one, and what they are called has only two digits of them.
fn room(mode: &str, scale: &str) -> Option<(u32, u32)> {
    let (w, h) = halves(mode).0.split_once('x')?;
    let [w, h] = [w, h].map(|side| side.parse::<u32>().ok().map(|side| side * 120));
    let ((w, h), scale) = (w.zip(h)?, scale.parse::<f64>().ok()?);
    let near = (scale * 120.0).round() as u32;
    let steps = [near, near.saturating_sub(1), near + 1];
    let step = steps.into_iter().find(|&step| step > 0 && w.is_multiple_of(step) && h.is_multiple_of(step))?;
    Some((w / step, h / step))
}

/// What to call a display. Two of one model are told apart by where they are plugged in.
pub fn display_name(d: &DisplaysConnectedRow, all: &[DisplaysConnectedRow]) -> String {
    match all.iter().filter(|other| other.title == d.title).count() {
        _ if d.title.is_empty() => d.name.clone(),
        1 => d.title.clone(),
        _ => format!("{} ({})", d.title, d.name),
    }
}

/// The ten workspaces the keys reach, and any other that has a rule.
pub fn workspaces(s: &AppState) -> Vec<Entry> {
    const ANYWHERE: &str = "-";
    let rules = s.metrics.table::<WorkspacesRulesRow>();
    let open = s.metrics.table::<WorkspacesOpenRow>();
    let displays = s.metrics.table::<DisplaysConnectedRow>();
    if displays.is_empty() {
        return Vec::new();
    }
    let mut names: Vec<String> = (1..=10).map(|n| n.to_string()).collect();
    names.extend(rules.iter().map(|r| r.workspace.clone()).filter(|w| w.parse().is_ok_and(|n: u32| n > 10)));
    let entry = |name: String| {
        let rule = rules.iter().find(|r| r.workspace == name);
        let (windows, apps) = open.iter().find(|w| w.name == name).map_or((0.0, ""), |w| (w.windows, w.apps.as_str()));
        let detail = match windows as u32 {
            // It has as many lines as with windows, so that nothing below it moves as they come and go.
            0 => "No windows".into(),
            1 => "1 window".into(),
            n => format!("{n} windows"),
        };
        let detail = if windows > 0.0 && !apps.is_empty() { format!("{detail} · {apps}") } else { detail };
        let display = rule.map_or("", |r| r.display.as_str());
        let persistent = rule.is_some_and(|r| r.persistent);
        let entry = Entry::new(name.clone(), format!("Workspace {name}")).detail(detail);
        if rule.is_some_and(|r| !r.removable && (r.persistent || !r.display.is_empty())) {
            let place = match displays.iter().find(|d| d.name == display) {
                Some(d) => display_name(d, &displays),
                None if display.is_empty() => "Kept open".into(),
                None => display.into(),
            };
            return entry.value(format!("{place}, set in your own configuration"));
        }
        // The picker and the switch each send what the other says, so they go by what was chosen just now.
        let chosen = s.metrics.asked(&Call::new(Action::WorkspacesAssign).with("workspace", name.as_str()));
        let part = |of: &str| chosen?.args.iter().find(|(name, _)| *name == of).map(|(_, value)| value);
        let (display, persistent) = match chosen {
            Some(_) => (
                part("display").and_then(|v| v.as_str()).unwrap_or_default(),
                part("persistent").is_some_and(|v| *v == true),
            ),
            None => (display, persistent),
        };
        const KEEP: &str = "Keep open when empty";
        // Of one display there is nothing to choose, except for a workspace that is on one that is gone.
        if let [only] = &displays[..]
            && (display.is_empty() || display == only.name)
        {
            let call = |action| Call::new(action).with("workspace", name.as_str());
            let keep = call(Action::WorkspacesAssign).with("display", only.name.as_str()).with("persistent", true);
            let flip = if persistent { call(Action::WorkspacesRelease) } else { keep };
            return entry.switch(KEEP, persistent, flip);
        }
        let mut options = vec![Offered::new(ANYWHERE, "Any display")];
        options.extend(displays.iter().map(|d| Offered::new(d.name.clone(), display_name(d, &displays))));
        let assign = |workspace: &str, display: &str, kept: bool| {
            let call = Call::new(Action::WorkspacesAssign).with("workspace", workspace);
            call.with("display", display).with("persistent", kept)
        };
        let workspace = name.clone();
        let entry = entry.pick(Pick {
            label: "Display",
            now: if display.is_empty() { ANYWHERE.into() } else { display.into() },
            options,
            // One that is kept when empty is so on another display, too.
            choose: Rc::new(move |display| match display {
                ANYWHERE => Call::new(Action::WorkspacesRelease).with("workspace", workspace.as_str()),
                _ => assign(&workspace, display, persistent),
            }),
            goes_back: true,
        });
        if display.is_empty() {
            return entry.locked(KEEP, "Choose a display first");
        }
        entry.switch(KEEP, persistent, assign(&name, display, !persistent))
    };
    names.into_iter().map(entry).collect()
}

/// What a profile would change: one setting by its name, and more by the pages that they are on.
fn would_change(settings: &[String]) -> String {
    if let [one] = settings {
        return match one.split_once(": ") {
            Some((page, name)) => format!("Changes {name} in {page}"),
            None => format!("Changes {one}"),
        };
    }
    let mut pages: Vec<_> = settings.iter().map(|name| name.split(": ").next().unwrap_or(name)).collect();
    pages.dedup();
    format!("Changes {} settings in {}", settings.len(), crate::pages::few(&pages))
}

/// What a settings file would change, before it does.
pub fn file_would_change(differs: &str) -> String {
    let all: Vec<_> = differs.split_whitespace().map(setting).collect();
    match all.len() {
        1 => format!("This changes 1 setting: {}.", which(&all)),
        n @ 0..=FEW => format!("This changes {n} settings: {}.", which(&all)),
        _ => format!("This changes {}.", which(&all)),
    }
}

/// What atmosd says of settings of which it couldn't change some, with the names that they have on the pages. Of
/// anything else that it says this is nothing.
pub fn told_of_missed(said: &str) -> Option<String> {
    const MISSED: &str = "Couldn't change ";
    let mut parts = said.split(MISSED);
    let mut told = parts.next()?.to_string();
    let mut any = false;
    for part in parts {
        any = true;
        let (names, reason) = part.split_once(": ")?;
        let known = |name: &str| if name.starts_with('"') { name.to_string() } else { setting(name) };
        let names: Vec<_> = names.split(", ").map(known).collect();
        told += &format!("{MISSED}{}: {reason}", which(&names));
    }
    any.then_some(told)
}

/// How many settings are told one by one.
const FEW: usize = 6;

/// A few settings by their names, or how many there are on which pages.
fn which(all: &[String]) -> String {
    let mut pages: Vec<(&str, Vec<&str>)> = Vec::new();
    for (page, name) in all.iter().map(|name| name.split_once(": ").unwrap_or(("", name))) {
        match pages.iter_mut().find(|(of, _)| *of == page) {
            Some((_, names)) => names.push(name),
            None => pages.push((page, vec![name])),
        }
    }
    if all.len() > FEW {
        let pages: Vec<_> = pages.iter().map(|(page, _)| *page).filter(|page| !page.is_empty()).collect();
        let on = if pages.is_empty() { String::new() } else { format!(" in {}", in_words(&pages)) };
        return format!("{} settings{on}", all.len());
    }
    // "Height" alone could be that of anything.
    let each: Vec<_> = pages
        .iter()
        .map(|(page, names)| if page.is_empty() { in_words(names) } else { format!("{} in {page}", in_words(names)) })
        .collect();
    in_words(&each.iter().map(String::as_str).collect::<Vec<_>>())
}

/// "Theme", "Theme and Font", "Theme, Font, and Border".
fn in_words(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [one, other] => format!("{one} and {other}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
    }
}

pub fn profiles(s: &AppState) -> Vec<Entry> {
    entries(s, |r: ProfilesSavedRow| {
        let call = |action| Call::new(action).with("name", r.name.clone());
        let differs: Vec<_> = r.differs.split_whitespace().map(setting).collect();
        let entry = Entry::new(r.name.clone(), r.name.clone()).detail(match r.settings {
            _ if !differs.is_empty() => would_change(&differs),
            1.0 => "1 setting".to_string(),
            n => format!("{n:.0} settings"),
        });
        // Its name alone could be anything: "Remove Work?"
        let asks = |verb: &str, action, says: &str| Button {
            title: Some(format!("{verb} the profile {}?", r.name)),
            ..Button::run(verb, call(action)).confirm(says)
        };
        let entry = match r.active {
            true => entry.value("In use"),
            false => entry.button(Button::run("Use", call(Action::ProfilesUse))).aside(asks(
                "Update",
                Action::ProfilesUpdate,
                "Replaces the settings in this profile with your current ones.",
            )),
        };
        entry.aside(asks("Remove", Action::ProfilesRemove, "The profile is deleted. Your settings stay as they are."))
    })
}

/// The layout of each workspace. Those above ten are there once they have one of their own.
pub fn layouts(s: &AppState) -> Vec<Entry> {
    const DEFAULT: &str = "default";
    let own = s.metrics.table::<WorkspacesLayoutsRow>();
    let mut numbers: Vec<u32> = (1..=10).chain(own.iter().filter_map(|r| r.workspace.parse().ok())).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let entry = |number: u32| {
        let name = number.to_string();
        let set = |workspace: &str| Call::new(Action::WorkspacesSetLayout).with("workspace", workspace);
        let chosen = s.metrics.asked(&set(&name)).and_then(|call| call.args.last()?.1.as_str());
        let saved = own.iter().find(|r| r.workspace == name).map(|r| r.layout.as_str());
        let now = chosen.or(saved).unwrap_or(DEFAULT).to_string();
        let all = [DEFAULT, "dwindle", "scrolling", "floating"];
        Entry::new(name.clone(), format!("Workspace {name}")).pick(Pick {
            label: "Tiling layout",
            now,
            options: all.map(|layout| Offered::new(layout, crate::pages::titled(layout))).into(),
            choose: Rc::new(move |layout| set(&name).with("layout", layout)),
            goes_back: true,
        })
    };
    numbers.into_iter().map(entry).collect()
}

/// What is to come, the next one first.
pub fn reminders(s: &AppState) -> Vec<Entry> {
    entries(s, |r: NotificationsRemindersRow| {
        let cancel = Call::new(Action::NotificationsCancelReminder).with("unit", r.unit.clone());
        let cancel = cancel.with("message", r.message.clone()).with("at", r.at);
        Entry::new(r.unit, r.message)
            .detail(format!("At {} · in {}", r.clock, Unit::Seconds.format(r.left)))
            .button(Button::run("Cancel", cancel))
    })
}

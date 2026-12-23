//! Displays, workspaces and profiles.

use std::rc::Rc;

use super::overview::setting;
use super::{entries, joined};
use crate::metrics::{
    Action, Call, DisplaysConnectedRow, Metric, Offered, ProfilesSavedRow, WorkspacesOpenRow, WorkspacesRulesRow,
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
        });
        let title = if r.title.is_empty() { r.name.clone() } else { r.title };
        let entry = Entry::new(r.name.clone(), title).detail(joined(&[&r.name, if r.on { "" } else { "Off" }]));
        if !r.on {
            return entry;
        }
        let entry = Entry { slide, ..entry };
        let pick = |label, now: String, options: Vec<Offered>, choose: fn(&str, &str) -> Call| {
            let display = r.name.clone();
            Pick { label, now, options, choose: Rc::new(move |value| choose(&display, value)), goes_back: false }
        };
        let mode = |mode: &str| Offered::new(mode, mode_name(mode));
        let words = |all: &str, name: fn(&str) -> String| all.split(' ').map(|v| Offered::new(v, name(v))).collect();
        entry
            .pick(pick("Resolution", r.mode, r.modes.split(' ').map(mode).collect(), |display, mode| {
                Call::new(Action::DisplaysSetMode).with("display", display).with("mode", mode)
            }))
            .pick(pick("Scale", format!("{}", r.scale), words(&r.scales, |v| format!("{v}×")), |display, scale| {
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

/// `6016x3384@60` as `6016 × 3384 at 60 Hz`.
pub(super) fn mode_name(mode: &str) -> String {
    let (size, rate) = mode.split_once('@').unwrap_or((mode, ""));
    format!("{} at {rate} Hz", size.replace('x', " × "))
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
        let windows = open.iter().find(|w| w.name == name).map_or(0.0, |w| w.windows);
        let detail = match windows as u32 {
            // It has as many lines as with windows, so that nothing below it moves as they come and go.
            0 => "No windows".into(),
            1 => "1 window".into(),
            n => format!("{n} windows"),
        };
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
        const KEEP: &str = "Keep open when empty";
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
        return format!("Changes {one}");
    }
    let mut pages: Vec<_> = settings.iter().map(|name| name.split(": ").next().unwrap_or(name)).collect();
    pages.dedup();
    format!("{} changes: {}", settings.len(), crate::pages::few(&pages))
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
        let entry = match r.active {
            true => entry.value("In use"),
            false => entry.button(Button::run("Use", call(Action::ProfilesUse))).button(
                Button::run("Update", call(Action::ProfilesUpdate))
                    .confirm("Replaces the settings in this profile with your current ones."),
            ),
        };
        entry.button(
            Button::run("Remove", call(Action::ProfilesRemove))
                .confirm("The profile is deleted. Your settings stay as they are."),
        )
    })
}

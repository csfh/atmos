//! What was changed, in the words of the pages, and what takes it back.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use super::apps::hook_title;
use super::look::{display_name, is_of_rate, mode_name, told_of_display};
use super::overview::setting;
use super::services::service_title;
use super::{head, joined};
use crate::arrange;
use crate::hub::Hub;
use crate::metrics::{
    Action, AgentsInstalledRow, AppsInstalledRow, AppsStartupRow, AtmosChangesRow, BarWidgetsRow, Call,
    DiagnosticsCrashesRow, DisplaysConnectedRow, DisplaysLightRow, HooksScriptsRow, Kind, Metric, Reading, State, Unit,
    Value,
};
use crate::pages::{Button, Does, Entry, Found, Mark, logged, write};
use crate::state::AppState;
use crate::ui::kit::capital;

/// What a value is called where it is chosen.
pub fn named(s: &AppState, metric: Metric, value: &Value) -> String {
    match value {
        Value::Text(text) if metric.kind() == Kind::Choice => option_name(s.metrics.get(metric), metric, text),
        Value::Text(ids) if metric == Metric::DockApps => {
            let apps = s.metrics.table::<AppsInstalledRow>();
            let name = |id: &str| apps.iter().find(|app| app.id == id).map_or(id.to_string(), |app| app.name.clone());
            if ids.is_empty() { "No apps".into() } else { ids.split(", ").map(name).collect::<Vec<_>>().join(", ") }
        }
        _ => write(metric, value),
    }
}

/// What an option in the log is called. What a menu offers is known only once its page was open.
pub fn option_name(reading: &Reading, metric: Metric, value: &str) -> String {
    if let Some(option) = reading.options.iter().find(|option| option.value == value) {
        return option.label.clone();
    }
    let words = |slug: &str| {
        let words = slug.split(['-', '_', ' ']).filter(|word| !word.is_empty());
        words.map(crate::pages::capital).collect::<Vec<_>>().join(" ")
    };
    match metric {
        Metric::AppearanceWallpaper => {
            let stem = std::path::Path::new(value).file_stem().map_or(value.into(), |stem| stem.to_string_lossy());
            // Themes number theirs, for the order.
            let name = stem.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['-', '_']);
            words(if name.is_empty() { &stem } else { name })
        }
        // The city, as in the menu.
        Metric::SystemTimezone => value.rsplit('/').next().unwrap_or(value).replace('_', " "),
        Metric::AppearanceTheme
        | Metric::DefaultsBrowser
        | Metric::DefaultsTerminal
        | Metric::DefaultsEditor
        | Metric::DefaultsAgent => words(value),
        _ => write(metric, &Value::Text(value.into())),
    }
}

/// What the log says about a display: `Dell U2720Q: 1.5× → 2×`.
struct OfDisplay<'a> {
    display: &'a str,
    was: &'a str,
    now: &'a str,
}

impl OfDisplay<'_> {
    fn read(text: &str) -> Option<OfDisplay<'_>> {
        let (display, change) = text.rsplit_once(": ")?;
        let (was, now) = change.split_once(" → ")?;
        Some(OfDisplay { display, was, now })
    }

    /// What makes it as it was, if that display is still there and can be so.
    fn back(&self, s: &AppState, action: Action) -> Option<Call> {
        let all = s.metrics.table::<DisplaysConnectedRow>();
        if action == Action::DisplaysArrange {
            return arrange::is(self.was, &all).map(|_| arrange::again(self.was));
        }
        let display = all.iter().find(|d| d.on && display_name(d, &all) == self.display)?;
        let offered = || display.scales.split(' ').any(|scale| Some(scale) == self.was.strip_suffix('×'));
        self.call(display, action).filter(|_| action != Action::DisplaysSetScale || offered())
    }

    fn call(&self, display: &DisplaysConnectedRow, action: Action) -> Option<Call> {
        let call = Call::new(action).with("display", display.name.clone());
        let bare = |unit: char| self.was.strip_suffix(unit);
        Some(match action {
            Action::DisplaysSetBrightness => call.with("brightness", bare('%')?.parse::<f64>().ok()?),
            Action::DisplaysSetScale => call.with("scale", bare('×')?),
            Action::DisplaysSetRotation => call.with("rotation", bare('°')?),
            Action::DisplaysSetMode => {
                call.with("mode", display.modes.split(' ').find(|mode| mode_name(mode) == self.was)?)
            }
            _ => return None,
        })
    }
}

/// A service in the log, such as `sshd.service (system)`. An older Atmos didn't write down whose it was.
fn served(text: &str) -> String {
    match text.rsplit_once(" (") {
        Some((name, "user)")) => joined(&[&service_title(name), "your service"]),
        Some((name, "system)")) => joined(&[&service_title(name), "system service"]),
        _ => service_title(text),
    }
}

/// What the log says about something that is on or off: `Firefox: Off`.
struct Switched<'a> {
    action: Action,
    /// The name of an agent or a program, or the file of a hook.
    what: &'a str,
    on: bool,
}

impl Switched<'_> {
    fn read<'a>(name: &str, text: &'a str) -> Option<Switched<'a>> {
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
    fn done(&self) -> &'static str {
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

    fn title(&self) -> String {
        match self.action {
            Action::HooksSet => hook_title(self.what.rsplit('/').next().unwrap_or(self.what)),
            _ => self.what.into(),
        }
    }

    /// What switches it back, if it still is as it was switched, and it is clear which one it was.
    fn back(&self, s: &AppState) -> Option<Call> {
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
pub(super) fn bare(path: &str) -> &str {
    path.strip_suffix(".sample").unwrap_or(path)
}

/// What can be changed of a single display, in the order to set it back: which scales there are
/// depends on the resolution.
const OF_DISPLAYS: [(Action, &str); 4] = [
    (Action::DisplaysSetMode, "resolution"),
    (Action::DisplaysSetRotation, "rotation"),
    (Action::DisplaysSetScale, "scale"),
    (Action::DisplaysSetBrightness, "brightness"),
];

/// A setting of one display that was changed, in the words of the log.
#[derive(serde::Deserialize)]
pub struct DisplayChanged {
    pub(super) name: String,
    #[serde(rename = "of")]
    pub(super) display: String,
    pub(super) was: String,
    pub(super) now: String,
}

/// What sets displays back that still are as they were made, and what to say of it. Then what to say
/// of those that can't be reached.
pub fn displays_back(
    changed: &[DisplayChanged],
    all: &[DisplaysConnectedRow],
    light: &[DisplaysLightRow],
) -> (Vec<(String, Call)>, Vec<String>) {
    let (mut backs, mut gone) = (Vec::new(), Vec::new());
    for (action, what) in OF_DISPLAYS {
        for c in changed.iter().filter(|c| c.name == action.name() && c.was != c.now) {
            let title = &c.display;
            let Some(display) = all.iter().find(|d| d.on && display_name(d, all) == *title) else {
                gone.push(format!("{title} is not connected, so its {what} can't be set back to {}.", c.was));
                continue;
            };
            let percent = |text: &str| text.strip_suffix('%').and_then(|v| v.parse::<f64>().ok());
            let (now, same) = match action {
                Action::DisplaysSetMode => (mode_name(&display.mode), false),
                Action::DisplaysSetRotation => (format!("{}°", display.rotation), false),
                Action::DisplaysSetScale => (format!("{}×", display.scale), false),
                _ => {
                    let Some(v) = light.iter().find(|l| l.name == display.name).map(|l| l.brightness) else { continue };
                    // A display may round what it is given.
                    let near = |text: &str| percent(text).is_some_and(|there| (there - v).abs() <= 2.0);
                    (format!("{v}%"), near(&c.now) && !near(&c.was))
                }
            };
            if !same && now != c.now {
                continue;
            }
            let change = OfDisplay { display: title, was: &c.was, now: &c.now };
            if let Some(call) = change.call(display, action) {
                backs.push((format!("set the {what} of {title} back from {now} to {}", c.was), call));
            }
        }
    }
    // Last, as they have to fit together.
    for c in changed.iter().filter(|c| c.name == Action::DisplaysArrange.name() && c.was != c.now) {
        match arrange::is(&c.now, all) {
            Some(true) => {
                let how = arrange::told(&c.was, all).unwrap_or_default();
                backs.push((format!("arrange the displays as before: {how}"), arrange::again(&c.was)));
            }
            Some(false) => {}
            None => gone.push("The displays are not the same ones, so they can't be arranged as before.".into()),
        }
    }
    (backs, gone)
}

/// One change for the many of a slider that is moved step by step, from the first value to the last.
fn at_once(rows: Vec<AtmosChangesRow>) -> Vec<AtmosChangesRow> {
    /// How far apart two steps may be, in milliseconds.
    const PAUSE: f64 = 60_000.0;
    let mut out: Vec<AtmosChangesRow> = Vec::new();
    let mut reached = f64::MAX;
    for row in rows {
        // The latest is first.
        let light = Action::DisplaysSetBrightness.name();
        let same = out.last().filter(|later| later.name == light && row.name == light && reached - row.at < PAUSE);
        if let Some((later, earlier)) =
            same.and_then(|later| OfDisplay::read(&later.now).zip(OfDisplay::read(&row.now)))
            && later.display == earlier.display
            && earlier.was != later.now
        {
            let all = format!("{}: {} → {}", later.display, earlier.was, later.now);
            reached = row.at;
            out.last_mut().expect("it is the last").now = all;
            continue;
        }
        let follows = out.last_mut().filter(|later| {
            Metric::from_name(&row.name).is_some_and(|m| m.kind() == Kind::Level)
                && (later.name == row.name && later.was.as_ref() == Some(&row.now))
                && (row.was.is_some() && row.was.as_ref() != Some(&later.now))
                && reached - row.at < PAUSE
        });
        reached = row.at;
        match follows {
            Some(later) => later.was = row.was,
            None => out.push(row),
        }
    }
    out
}

/// How many values the tooltip of a change tells.
const TOLD: usize = 10;

/// Changes of one setting that somebody went on with, as with one theme after the other.
struct Tries {
    /// From what it was before the first to what it is since the last.
    row: AtmosChangesRow,
    /// What it was meanwhile, the first included. The latest is first.
    steps: Vec<String>,
}

/// One row for changes of the same setting that follow each other closely.
fn tried(rows: Vec<AtmosChangesRow>) -> Vec<Tries> {
    /// How long somebody looks at one before the next, in milliseconds.
    const LOOK: f64 = 5.0 * 60_000.0;
    let mut out: Vec<Tries> = Vec::new();
    let mut reached = f64::MAX;
    for row in rows {
        let goes_on = out.last_mut().filter(|later| {
            let setting = later.row.name == row.name && Metric::from_name(&row.name).is_some();
            setting && row.was.is_some() && later.row.was.as_ref() == Some(&row.now) && reached - row.at < LOOK
        });
        reached = row.at;
        match goes_on {
            Some(later) => {
                later.steps.extend(row.was.clone());
                later.row.was = row.was;
                // It stays the same row when there is one more.
                later.row.id = row.id;
            }
            None => out.push(Tries { steps: row.was.clone().into_iter().collect(), row }),
        }
    }
    out
}

/// Whether something that was chosen can't be chosen again, such as a headset that is unplugged. Before the menu
/// of a setting has been read, nobody knows.
fn gone(s: &AppState, metric: Metric, value: &Value) -> bool {
    let (Value::Text(value), now) = (value, s.metrics.get(metric)) else { return false };
    // Somebody's own format isn't in the menu, and can be used again.
    let own = matches!(metric, Metric::BarClock | Metric::BarClockSide);
    let known = now.state == State::Ok && !now.options.is_empty();
    known && !own && metric.kind() == Kind::Choice && !now.options.iter().any(|option| option.value == *value)
}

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
        let title = match (&switched, Action::from_name(&r.name).and_then(crate::pages::deed)) {
            (Some(change), Some((hub, _))) => format!("{}: {}", hub.label(), change.done()),
            (None, Some((hub, _))) if is_of_rate(&r.now) => format!("{}: Refresh rate", hub.label()),
            _ => setting(&r.name),
        };
        let show = |text: &str| match metric.and_then(|m| Some((m, logged(m, text)?))) {
            Some((metric, value)) => {
                let offered = s.metrics.get(metric).options.iter().any(|option| option.value == text);
                let before = called.get(&(r.name.clone(), text.into())).filter(|_| !offered);
                before.cloned().unwrap_or_else(|| named(s, metric, &value))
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

/// Which of the groups a change is in by its age, of which its row tells days from the first whole one on.
fn past(at: f64) -> (&'static str, &'static str) {
    const DAY: f64 = 86_400_000.0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0;
    match (now - at) / DAY {
        days if days < 1.0 => ("day", "Last 24 hours"),
        days if days < 7.0 => ("week", "Last 7 days"),
        days if days < 30.0 => ("month", "Last 30 days"),
        _ => ("older", "Older changes"),
    }
}

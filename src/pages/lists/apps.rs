//! Agents, apps, packages, hooks and variables.

use std::rc::Rc;

use super::changes::bare;
use super::{entries, head, joined, storage};
use crate::hub::Hub;
use crate::metrics::{
    Action, AgentsInstalledRow, AppsInstalledRow, AppsStartupRow, BarWidgetsRow, Call, EnvironmentVariablesRow,
    HooksScriptsRow, Metric, Offered, SoftwarePackagesRow, SoftwareUpdatesRow, State, SystemChannelsRow,
};
use crate::pages::{Button, Does, Entry, HIDDEN, Mark, Pick, capital};
use crate::state::{AppState, Field};

/// What starts the server that agents talk to.
const MCP: &str = "atmos mcp";

pub fn agents(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AgentsInstalledRow| {
        let entry = Entry::new(r.id.clone(), r.name).mark(Mark::App(r.icon));
        if !r.can_connect {
            let copy = Button {
                label: "Copy command".into(),
                does: Does::Copy(MCP),
                confirm: None,
                tells: String::new(),
                of: "",
                title: None,
                fields: Vec::new(),
                asks: None,
                danger: false,
            };
            let entry = entry.detail(format!("Add {MCP} to its MCP servers yourself."));
            return Entry { code: MCP.into(), ..entry }.button(copy);
        }
        let flip = Call::new(Action::AgentsConnect).with("id", r.id).with("on", !r.connected);
        entry.switch("Connected", r.connected, flip)
    })
}

pub fn startup(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AppsStartupRow| {
        let flip = Call::new(Action::AppsSetStartup).with("id", r.id.clone()).with("on", !r.on);
        let says = r.comment.filter(|comment| !comment.trim().eq_ignore_ascii_case(&r.name));
        // Another fact follows it.
        let says = says.unwrap_or_default();
        let says = says.trim().trim_end_matches('.');
        let entry = Entry::new(r.id, r.name).runs(says, r.command).mark(Mark::App(r.icon));
        entry.switch("Starts at login", r.on, flip)
    })
}

pub fn apps(s: &AppState) -> Vec<Entry> {
    entries(s, |r: AppsInstalledRow| {
        let call = |action| Call::new(action).with("id", r.id.clone());
        let flip = call(Action::AppsSetStartup).with("on", !r.at_login);
        let entry = Entry::new(r.id.clone(), r.name.clone()).about(r.comment.clone()).mark(Mark::App(r.icon.clone()));
        let asked = match r.uninstalls.as_deref() {
            Some("web app") => {
                Some("This removes the web app from this machine. Your account and data on the website stay.")
            }
            Some("Flatpak app") => Some(
                "Opens a terminal window that shows what is removed before you confirm. The app's own data stays in your home folder.",
            ),
            Some("launcher") => {
                Some("Moves the launcher to the trash, so that the app is no longer listed. Nothing else is removed.")
            }
            Some("terminal app") => Some("This removes the app's launcher. The program it opens stays installed."),
            Some(_) => Some(
                "Opens a terminal window that asks for your password. It shows what else is removed before you confirm.",
            ),
            None => None,
        };
        let only_launcher = r.uninstalls.as_deref() == Some("launcher");
        let uninstall = |asked: &str| {
            let button = |label| Button::run(label, call(Action::AppsUninstall)).confirm(asked);
            if only_launcher {
                Button { title: Some(format!("Remove the launcher of {}?", r.name)), ..button("Remove launcher") }
            } else {
                button("Uninstall")
            }
        };
        let asides = std::iter::once(shortcut_to(&r)).chain(asked.map(uninstall)).collect();
        let entry = Entry { docks: true, asides, ..entry.button(Button::run("Open", call(Action::AppsOpen))) };
        entry.switch("Starts at login", r.at_login, flip)
    })
}

/// Adds a shortcut that opens an app. Only the keys are left to choose.
fn shortcut_to(app: &AppsInstalledRow) -> Button {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let file = format!("{}.desktop", app.id);
    let file = if file.chars().all(plain) { file } else { format!("'{}'", file.replace('\'', r"'\''")) };
    // As Omarchy's own launcher does it.
    let command = format!("uwsm-app -- gtk-launch -- {file}");
    let call = Call::new(Action::KeysAddShortcut).with("name", app.name.clone()).with("command", command);
    let button = Button::run("Add shortcut", call).tells(&format!("Opens {} when you press the keys.", app.name));
    let button = Button { title: Some(format!("Add a shortcut for {}", app.name)), ..button };
    let button = button.field(Field::new("keys", "Keys").example("Super + Shift + R"));
    button.field(Field::new("name", "Name")).field(Field::new("command", "Command").long())
}

/// The apps that are always in the dock, in its order, and a menu of the others.
pub fn docked(s: &AppState) -> Vec<Entry> {
    let (pinned, apps) = (s.docked(), s.metrics.table::<AppsInstalledRow>());
    if s.metrics.get(Metric::DockPinned).state == State::Unavailable {
        // There is no dock to add one to.
        return Vec::new();
    }
    let others = apps.iter().filter(|app| !pinned.contains(&app.id));
    let others = others.map(|app| Offered { icon: app.icon.clone(), ..Offered::new(&*app.id, &*app.name) });
    let add = Pick {
        label: "App",
        now: "Choose an app".into(),
        options: others.collect(),
        choose: Rc::new(|id| Call::new(Action::DockPin).with("id", id)),
        goes_back: false,
    };
    let add = Entry::new("add", "Add an app").mark(Mark::Page(Hub::Applications)).pick(add);
    let rows = pinned.into_iter().map(|id| {
        let app = apps.iter().find(|app| app.id == id);
        let entry = Entry::new(id.clone(), app.map_or(&*id, |app| &app.name));
        let entry = entry.mark(Mark::App(app.map(|app| app.icon.clone()).unwrap_or_default()));
        // It has its place in the dock all the same, once it is installed again.
        let gone = app.is_none() && !apps.is_empty();
        let entry = if gone { entry.detail("Not an installed app") } else { entry };
        let remove = Call::new(Action::DockUnpin).with("id", id);
        let tells = Some((remove.clone(), &[Action::DockMove][..]));
        Entry { moves: true, tells, ..entry.button(Button::run("Remove", remove)) }
    });
    std::iter::once(add).chain(rows).collect()
}

/// What there is for the bar, whether it comes with Omarchy or was added.
pub fn widgets(s: &AppState) -> Vec<Entry> {
    let no_tray = s.metrics.table::<BarWidgetsRow>().iter().any(|r| r.id == "omarchy.tray" && !r.on);
    entries(s, |r: BarWidgetsRow| {
        let flip = Call::new(Action::BarSetWidget).with("id", r.id.clone()).with("on", !r.on);
        let about = match widget_about(&r.id) {
            _ if !r.replaces.is_empty() => format!("Replaces the widget {}", r.replaces),
            Some(about) => about.into(),
            None => r.about.trim_end_matches('.').into(),
        };
        let about = match r.section == "tray" {
            true if no_tray => "Not visible while System tray is off".into(),
            true => format!("In the system tray · {about}"),
            false => about,
        };
        let remove = Call::new(Action::BarRemovePlugin).with("id", r.id.clone());
        let asked = "Moves its plugin to the trash. Its place on the bar and its settings are forgotten.";
        let remove = r.own.then(|| Button::run("Remove", remove).confirm(asked).of("the plugin"));
        Entry {
            asides: remove.into_iter().collect(),
            ..Entry::new(r.id, r.name).about(about).switch("On the bar", r.on, flip)
        }
    })
}

/// What a widget of Omarchy shows, where its own words for that are for those who build them.
fn widget_about(id: &str) -> Option<&'static str> {
    Some(match id.strip_prefix("omarchy.")? {
        "agents" => "Usage and limits of your AI subscriptions",
        "audio" => "Volume, output device, and the volume of each program",
        "bluetooth" => "Bluetooth devices, to connect and disconnect",
        "camera" => "Picture settings, while a supported camera is in use",
        "clock" => "Time and date, with a calendar",
        "dropbox" => "Storage usage and recently synced files",
        "elsewhen" => "Time in other cities",
        "indicators" => "Icons for Do Not Disturb, night light, recordings, and more",
        "keyboard-layout" => "Current keyboard layout",
        "media" => "What is playing, with playback controls",
        "menu" => "Opens the Omarchy menu",
        "microphone" => "Whether the microphone is muted",
        "mv7plus" => "Microphone settings, while a Shure MV7+ is connected",
        "network" => "Wi-Fi networks and the connection",
        "system-update" => "Shows when an update of Omarchy is available",
        "tailscale" => "Tailscale connection and your other machines",
        "tray" => "Icons of programs that run in the background",
        "weather" => "Current weather, with a forecast",
        "workspaces" => "Workspaces by number",
        _ => return None,
    })
}

/// A package's version without its epoch: `7.3.10-4` for `1:7.3.10-4`.
fn tail(version: &str) -> &str {
    version.split_once(':').map_or(version, |(_, tail)| tail)
}

/// The version that a program's makers gave it: `7.3.10` for `1:7.3.10-4`. The rest is Arch's
/// count of how often it was packaged.
pub(super) fn version(version: &str) -> &str {
    let all = tail(version);
    all.rsplit_once('-').map_or(all, |(own, _)| own)
}

/// Where Omarchy's releases come from. The one in use has no button.
pub fn channels(s: &AppState) -> Vec<Entry> {
    entries(s, |r: SystemChannelsRow| {
        let (name, about) = match r.id.as_str() {
            "stable" => ("Stable", "Tested releases, for everyday use."),
            "rc" => ("Release candidate", "The next release, while it is being tested."),
            "edge" => ("Edge", "The newest changes, which can break things."),
            _ => ("Development", "Omarchy's source code, for those who work on it."),
        };
        let entry = Entry::new(r.id.clone(), name).detail(about);
        if r.on {
            return entry.value("In use");
        }
        let switch = Button::run("Switch", Call::new(Action::SystemSetChannel).with("channel", r.id));
        let asked = "Moves Omarchy and every package to the versions of this channel. Opens a terminal window that asks for your password.";
        entry.button(Button {
            title: Some(format!("Switch to the {} channel?", name.to_lowercase())),
            ..switch.confirm(asked)
        })
    })
}

/// How many updates there are, beside the button that installs them.
pub fn waiting(updates: usize) -> String {
    match updates {
        0 => "Up to date".into(),
        1 => "1 update".into(),
        n => format!("{n} updates"),
    }
}

pub fn updates(s: &AppState) -> Vec<Entry> {
    entries(s, |r: SoftwareUpdatesRow| {
        let (old, new) = (version(&r.version), version(&r.available));
        // Only packaged anew: then what tells them apart is what was left out.
        let same = old == new;
        let (old, new) = if same { (tail(&r.version), tail(&r.available)) } else { (old, new) };
        let entry = Entry::new(r.name.clone(), r.name.clone()).version(match old == new {
            true => format!("{} → {}", r.version, r.available),
            false => format!("{old} → {new}"),
        });
        let restart = if r.restart == Some(true) { "Needs a restart" } else { "" };
        entry.detail(joined(&[restart, &described(&r.name, r.about.as_deref().unwrap_or_default())]))
    })
}

/// What a package says it is, unless that is only its name once more. Some begin in small letters.
fn described(name: &str, about: &str) -> String {
    let first = about.split_whitespace().next().unwrap_or_default();
    if about.eq_ignore_ascii_case(name) {
        return String::new();
    }
    // Names such as eBPF, and its own, are written as they are.
    if first != name && first.chars().all(|c| c.is_ascii_lowercase()) { capital(about) } else { about.into() }
}

pub fn packages(s: &AppState) -> Vec<Entry> {
    entries(s, |r: SoftwarePackagesRow| {
        // Nothing takes no room: then it isn't known.
        let size = if r.size > 0.0 { storage(r.size) } else { String::new() };
        let remove =
            Button::run("Remove", Call::new(Action::SoftwareRemove).with("name", r.name.clone())).of("the package");
        let about = described(&r.name, &r.about);
        Entry::new(r.name.clone(), r.name)
            .detail(about)
            .version(version(&r.version))
            .amount(size)
            .weight(r.size)
            .button(remove.confirm("Opens a terminal window that asks for your password and removes the package."))
    })
}

/// When Omarchy runs the scripts of an event.
pub fn happens(event: &str) -> String {
    match event {
        "battery-low" => "When the battery is low".into(),
        "font-set" => "When the font changes".into(),
        "post-boot" => "When the desktop starts".into(),
        "post-update" => "After an Omarchy update".into(),
        "pre-refresh-pacman" => "When the package sources are reset".into(),
        "theme-set" => "When the theme changes".into(),
        // Other programs have events of their own.
        other => format!("When another program runs “{other}”"),
    }
}

/// What to call a hook, by the name of its file.
pub fn hook_title(file: &str) -> String {
    let name = [".hook", ".sh"].iter().find_map(|end| file.strip_suffix(end)).unwrap_or(file);
    // A number at the start is only for their order.
    let name = match name.split_once('-') {
        Some((order, rest)) if !rest.is_empty() && order.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => name,
    };
    crate::pages::titled(name)
}

pub fn hooks(s: &AppState) -> Vec<Entry> {
    let all = s.metrics.table::<HooksScriptsRow>();
    entries(s, |r: HooksScriptsRow| {
        let call = |action| Call::new(action).with("path", r.path.clone());
        // It stays the same row when it is switched, though its file gets another name. Somebody may
        // have both files.
        let twice = all.iter().filter(|other| bare(&other.path) == bare(&r.path)).count() > 1;
        let key = if twice { &r.path } else { bare(&r.path) };
        let mut entry = Entry::new(key, hook_title(&r.name))
            .detail(happens(&r.event))
            .switch("Runs", r.on, call(Action::HooksSet).with("on", !r.on))
            .button(Button::run("Edit", call(Action::HooksEdit)));
        let remove = Button::run("Remove", call(Action::HooksRemove)).confirm("Moves the script to the trash.");
        entry.asides.push(remove.of("the script"));
        entry
    })
}

pub fn variables(s: &AppState) -> Vec<Entry> {
    let mut all = s.metrics.table::<EnvironmentVariablesRow>();
    // What begins so is for a program's own use, or a shell's.
    all.sort_by_key(|r| (!r.mine, r.file.is_none(), r.name.starts_with('_')));
    let begins = [
        (all.iter().position(|r| r.mine), "added", "Added variables"),
        (all.iter().position(|r| !r.mine && r.file.is_some()), "files", "Variables from settings files"),
        (all.iter().position(|r| !r.mine && r.file.is_none()), "other", "Other variables"),
    ];
    let groups: Vec<_> = begins.into_iter().filter_map(|(at, name, title)| Some((at?, name, title))).collect();
    let entry = |r: EnvironmentVariablesRow| {
        let call = |action| Call::new(action).with("name", r.name.clone());
        let shown = if r.secret { HIDDEN.into() } else { r.value.clone() };
        let entry = Entry { copies: r.value.clone(), ..Entry::new(r.name.clone(), r.name.clone()).detail(shown) };
        if !r.mine {
            // Set again in Atmos it would still be in there, to be wondered at later.
            return match r.file {
                Some(file) => entry.value(file).button(Button::run("Edit file", call(Action::EnvironmentEdit))),
                None => entry,
            };
        }
        let change = Button::run("Change", call(Action::EnvironmentSet).with("value", r.value)).of("the variable");
        let value = Field::new("value", "Value");
        entry
            .button(
                change
                    .field(if r.secret { value.secret() } else { value.long() })
                    .tells("Applies to programs you open from now on."),
            )
            .aside(
                // Hyprland sets variables as it reads its settings again, but forgets none.
                Button::run("Remove", call(Action::EnvironmentRemove))
                    .of("the variable")
                    .confirm("Programs you open can still have this variable until you log in again."),
            )
    };
    let mut rows: Vec<Entry> = all.into_iter().map(entry).collect();
    head(&mut rows, &groups);
    rows
}

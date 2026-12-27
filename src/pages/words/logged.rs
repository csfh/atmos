//! What atmosd's log says, in the words of the pages.

use crate::hub::Hub;
use crate::metrics::{Action, Kind, Metric, Value};
use crate::pages::controls_of;
use crate::pages::places::home_of;
use crate::pages::{Item, Section, of};

/// A value as atmosd's log writes it, or None when it isn't one of this metric.
pub fn logged(metric: Metric, text: &str) -> Option<Value> {
    match metric.kind() {
        Kind::Toggle => text.parse().ok().map(Value::Flag),
        Kind::Level | Kind::Timeseries => text.parse().ok().map(Value::Number),
        Kind::Choice | Kind::Text | Kind::Fact => Some(Value::Text(text.into())),
        Kind::Table => None,
    }
}

/// The page of an action that atmosd remembers, and what was done there.
pub fn deed(action: Action) -> Option<(Hub, &'static str)> {
    use Action as A;
    if let Some((hub, _)) = controls_of(action) {
        return Some((hub, "Device setting"));
    }
    Some(match action {
        A::AccountsSetPicture => (Hub::Accounts, "Picture"),
        A::AgentsConnect => (Hub::Agentic, "Connected"),
        A::AppearanceAddWallpaper => (Hub::Appearance, "Wallpaper added"),
        A::AppearanceRemoveIconSet => (Hub::Appearance, "Icon set removed"),
        A::AppearanceRemoveTheme => (Hub::Appearance, "Theme removed"),
        A::AppearanceRemoveWallpaper => (Hub::Appearance, "Wallpaper removed"),
        A::AppsAddTerminal => (Hub::Applications, "Terminal app added"),
        A::AppsAddWeb => (Hub::Applications, "Web app added"),
        A::AppsSetStartup => (Hub::Applications, "Starts at login"),
        A::IdleDrawScreensaver | A::IdleRestoreScreensaver => (Hub::Idle, "Screensaver text"),
        A::HooksAdd => (Hub::Hooks, "Script added"),
        A::HooksRemove => (Hub::Hooks, "Script removed"),
        A::InputAddCompose => (Hub::Input, "Compose sequence added"),
        A::InputChangeCompose => (Hub::Input, "Compose sequence changed"),
        A::InputRemoveCompose => (Hub::Input, "Compose sequence removed"),
        A::KeysAddShortcut => (Hub::Keybindings, "Shortcut added"),
        A::KeysChangeShortcut => (Hub::Keybindings, "Shortcut changed"),
        A::KeysRemoveShortcut => (Hub::Keybindings, "Shortcut removed"),
        A::BarRemovePlugin => (Hub::Bar, "Plugin removed"),
        A::BarSetWidget => (Hub::Bar, "On the bar"),
        A::AudioMuteProgram => (Hub::Sound, "App muted"),
        A::AudioSetProgramVolume => (Hub::Sound, "App volume"),
        A::BluetoothConnect => (Hub::Bluetooth, "Connected"),
        A::BluetoothDisconnect => (Hub::Bluetooth, "Disconnected"),
        A::BluetoothForget => (Hub::Bluetooth, "Forgotten"),
        A::BluetoothPair => (Hub::Bluetooth, "Paired"),
        A::DiagnosticsIgnore => (Hub::Diagnostics, "Problem ignored"),
        A::DiagnosticsNotifyCrashes => (Hub::Diagnostics, "Crash notifications"),
        A::DisplaysArrange => (Hub::Displays, "Arrangement"),
        A::DisplaysSetBrightness => (Hub::Displays, "Brightness"),
        A::DisplaysSetMode => (Hub::Displays, "Resolution"),
        A::DisplaysSetRotation => (Hub::Displays, "Rotation"),
        A::DisplaysSetScale => (Hub::Displays, "Scale"),
        A::DisksRestore => (Hub::Disks, "Restored from the trash"),
        A::DockMove => (Hub::Bar, "Moved in the dock"),
        A::DockPin => (Hub::Bar, "Added to the dock"),
        A::DockUnpin => (Hub::Bar, "Removed from the dock"),
        A::EnvironmentRemove => (Hub::Environment, "Variable removed"),
        A::EnvironmentSet => (Hub::Environment, "Variable set"),
        A::HooksSet => (Hub::Hooks, "Script enabled"),
        A::NetworkVpn => (Hub::Network, "VPN connected"),
        A::NetworkWifiForget => (Hub::Network, "Forgotten"),
        A::NetworkWifiJoin => (Hub::Network, "Connected"),
        A::NotificationsCancelReminder => (Hub::Notifications, "Reminder canceled"),
        A::OmafileUse => (Hub::Omafile, "Settings loaded"),
        A::ProfilesRemove => (Hub::Profiles, "Removed"),
        A::ProfilesSave => (Hub::Profiles, "Saved"),
        A::ProfilesUpdate => (Hub::Profiles, "Updated"),
        A::ProfilesUse => (Hub::Profiles, "Used"),
        A::ServicesDisable => (Hub::Services, "No longer starts automatically"),
        A::ServicesEnable => (Hub::Services, "Starts automatically"),
        A::ServicesStart => (Hub::Services, "Started"),
        A::ServicesStop => (Hub::Services, "Stopped"),
        A::WorkspacesAssign => (Hub::Workspaces, "Display assigned"),
        A::WorkspacesSetLayout => (Hub::Windows, "Tiling layout"),
        A::WorkspacesRelease => (Hub::Workspaces, "Display unassigned"),
        _ => return None,
    })
}

/// What the pages call something, and the page that has it: a width alone could be anything's.
#[derive(Clone, PartialEq, Debug)]
pub struct Named {
    /// None when the name says as much, or no page has it.
    pub page: Option<Hub>,
    pub name: String,
}

impl From<String> for Named {
    fn from(name: String) -> Named {
        Named { page: None, name }
    }
}

impl std::fmt::Display for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.page {
            Some(page) => write!(f, "{}: {}", page.label(), self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// What the pages call the setting, the reading or the action with this name, or else that in words.
pub fn setting(name: &str) -> Named {
    let shown = || Metric::from_name(name).and_then(shown_as);
    changed(name).or_else(shown).unwrap_or_else(|| super::titled(&name.replace(['.', '_'], " ")).into())
}

/// What the pages call a setting or an action.
fn changed(name: &str) -> Option<Named> {
    let called = |hub: Hub, name: &str| Some(Named { page: Some(hub), name: name.into() });
    if let Some((hub, what)) = Action::from_name(name).and_then(deed) {
        return called(hub, what);
    }
    let all = Hub::ALL.iter().filter(|&&hub| hub != Hub::Home).flat_map(|&hub| of(hub).iter().map(move |s| (hub, s)));
    all.flat_map(|(hub, s)| s.items.iter().map(move |item| (hub, item))).find_map(|(hub, item)| match item {
        Item::Set(metric, label, _) | Item::With(metric, label, ..) if metric.name() == name => called(hub, label),
        Item::Draw(drawing, _) => {
            let (_, label, _) = drawing.chooses().filter(|(metric, ..)| metric.name() == name)?;
            called(hub, label)
        }
        _ => {
            let runs = item.runs();
            called(hub, runs.iter().find(|run| run.action.name() == name)?.label)
        }
    })
}

/// What the pages call something they only show: its chart, or else the section it is in.
fn shown_as(metric: Metric) -> Option<Named> {
    let charted = |section: &Section| {
        section.items.iter().find_map(|item| match item {
            Item::Chart(of, label) if *of == metric => Some(*label),
            _ => None,
        })
    };
    let chart = of(Hub::Monitor).iter().find_map(charted).map(|label| (Hub::Monitor, label));
    let (hub, name) = chart.or_else(|| home_of(metric).map(|home| (home.hub, home.section)))?;
    // A section may be called like its page.
    Some(Named { page: Some(hub).filter(|hub| hub.label() != name), name: name.into() })
}

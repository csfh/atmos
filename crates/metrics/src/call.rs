//! An action with its arguments.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use super::Action;

impl Action {
    /// Whether it sets one of the controls that a device has, such as the zoom of a webcam. All of those take the
    /// id of the control, and what to set it to.
    pub fn sets_a_control(self) -> bool {
        matches!(self.takes(), [("id", ..), ("to", ..)])
    }
}

/// An action that atmosd proposes, with its arguments.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Step {
    pub name: String,
    #[serde(default)]
    pub with: BTreeMap<String, Json>,
}

impl Step {
    /// How it is asked for. A later atmosd may know actions that this program doesn't.
    pub fn call(&self) -> Option<Call> {
        let action = Action::from_name(&self.name)?;
        let given = |(name, ..): &(&'static str, _, _)| Some((*name, self.with.get(*name)?.clone()));
        Some(Call { action, args: action.takes().iter().filter_map(given).collect() })
    }
}

/// An action with its arguments.
#[derive(Clone, PartialEq, Debug)]
pub struct Call {
    pub action: Action,
    pub args: Vec<(&'static str, Json)>,
}

impl Call {
    pub fn new(action: Action) -> Call {
        Call { action, args: Vec::new() }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Json>) -> Call {
        self.args.retain(|(had, _)| *had != name);
        self.args.push((name, value.into()));
        self
    }

    /// How atmosd is asked for it.
    pub fn request(&self) -> Json {
        let args: serde_json::Map<_, _> = self.args.iter().map(|(name, v)| (name.to_string(), v.clone())).collect();
        json!({"op": "actions.run", "key": self.action.name(), "value": args})
    }

    /// What tells it apart from the same action on another item: its first argument, or all of
    /// them when that isn't the name of anything. A service can be there twice, the user's own and
    /// the system's. A file that is chosen for a button is no part of it: its row was there before.
    pub fn key(&self) -> String {
        let has_a_row = matches!(
            self.action,
            Action::AccountsSetPicture
                | Action::AppearanceAddWallpaper
                | Action::DiagnosticsSave
                | Action::HooksAdd
                | Action::IdleDrawScreensaver
                | Action::OmafileSave
                | Action::OmafileUse
        );
        if has_a_row {
            return self.action.name().into();
        }
        match &self.args[..] {
            [(_, Json::String(item)), rest @ ..] => {
                let own = rest.iter().any(|(name, value)| *name == "user" && *value == true);
                format!("{} {item}{}", self.action.name(), if own { " of the user" } else { "" })
            }
            args => args.iter().fold(self.action.name().to_string(), |key, (_, value)| format!("{key} {value}")),
        }
    }

    /// What this changes for the switch or a picker of a row, and nothing for all else. It is the same for all that
    /// can be chosen there.
    pub fn subject(&self) -> Option<String> {
        let (_, of) = self.args.first()?;
        Some(match self.action {
            action if action.sets_a_control() => self.key(),
            Action::AgentsConnect
            | Action::AppsSetStartup
            | Action::AudioMuteProgram
            | Action::BarSetWidget
            | Action::DiagnosticsNotifyCrashes
            | Action::NetworkVpn
            | Action::DisplaysSetMode
            | Action::DisplaysSetScale
            | Action::DisplaysSetRotation
            | Action::DockMove => self.key(),
            // One of the same name may be the user's own.
            Action::ServicesEnable | Action::ServicesDisable => format!("services at start {:?}", self.args),
            // Its file has another name while it is off.
            Action::HooksSet => format!("hook {}", of.as_str()?.trim_end_matches(".sample")),
            Action::WorkspacesSetLayout => format!("layout {of}"),
            Action::WorkspacesAssign | Action::WorkspacesRelease => format!("workspace {of}"),
            // There is one menu for all of them.
            Action::DockPin => self.action.name().into(),
            _ => return None,
        })
    }

    /// For what flips the switch of a row: whether that is on then.
    pub fn turns_on(&self) -> bool {
        match self.action {
            Action::ServicesEnable => true,
            Action::ServicesDisable => false,
            _ if self.action.sets_a_control() => matches!(self.args.last(), Some((_, Json::String(to))) if to == "on"),
            _ => matches!(self.args.last(), Some((_, Json::Bool(true)))),
        }
    }

    /// For what flips the switch of a row: what flips it back once that is done.
    pub fn opposite(&self) -> Call {
        let mut call = self.clone();
        match self.action {
            Action::ServicesEnable => call.action = Action::ServicesDisable,
            Action::ServicesDisable => call.action = Action::ServicesEnable,
            // On which display it was isn't known here.
            Action::WorkspacesRelease => {}
            _ => {
                let on = self.turns_on();
                // The file of a hook has another name while it is off.
                if let (Action::HooksSet, Some((_, Json::String(path)))) = (self.action, call.args.first_mut()) {
                    *path = if on { path.trim_end_matches(".sample").into() } else { format!("{path}.sample") };
                }
                if let Some((_, last)) = call.args.last_mut() {
                    *last = match self.action.sets_a_control() {
                        true => json!(if on { "off" } else { "on" }),
                        false => json!(!on),
                    };
                }
            }
        }
        call
    }
}

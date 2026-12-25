//! Doing what a dialog is about.

use super::field::Field;
use super::files::on_file;
use super::{Dialog, Overlay, Step, Target};
use crate::metrics::{
    Action, Call, EnvironmentVariablesRow, InputComposeRow, KeysShortcutsRow, Kind, NotificationsRemindersRow,
    ProfilesSavedRow, Value,
};
use crate::pages;
use crate::scale;
use crate::state::AppState;

impl AppState {
    /// What a field of a dialog is about to change: the value of the setting, or what the call has
    /// for it already.
    pub(super) fn now(&self, target: &Target, field: &Field) -> String {
        match target {
            Target::Set(metric) => match self.metrics.number(*metric) {
                Some(v) => pages::write(*metric, &Value::Number(v)),
                None => self.metrics.text(*metric).unwrap_or_default().into(),
            },
            Target::Level(lever) => {
                self.level(lever).map_or(String::new(), |v| pages::write(lever.metric, &Value::Number(v)))
            }
            Target::Run(call) => {
                let had = call.args.iter().find(|(name, _)| *name == field.name);
                had.and_then(|(_, value)| value.as_str()).unwrap_or_default().into()
            }
        }
    }

    /// Whether a dialog that changes something was left with all of it as it is.
    fn unchanged(&self, dialog: &Dialog) -> bool {
        // It may be written another way, as without its unit.
        let number = match &dialog.target {
            Target::Set(metric) => self.metrics.number(*metric).map(|is| (*metric, is)),
            Target::Level(lever) => self.level(lever).map(|is| (lever.metric, is)),
            Target::Run(_) => None,
        };
        let same = |field: &Field| {
            let now = self.now(&dialog.target, field);
            let typed = self.typed(&field.key());
            !now.trim().is_empty() && typed.trim() == now.trim()
                || number.is_some_and(|(of, is)| scale::typed(of, typed) == Ok(is))
        };
        !dialog.fields.is_empty() && dialog.fields.iter().all(same)
    }

    /// Whether a dialog still needs this field.
    pub fn lacks(&self, field: &Field) -> bool {
        !field.optional && self.typed(&field.key()).trim().is_empty()
    }

    /// What a dialog that adds something says when the name typed is taken.
    pub(super) fn replaced(&self, dialog: &Dialog) -> Option<String> {
        let Target::Run(call) = &dialog.target else { return None };
        let field = dialog.fields.iter().find(|field| field.name == "name")?;
        let name = self.typed(&field.key()).trim();
        match call.action {
            Action::EnvironmentSet => {
                let all = self.metrics.table::<EnvironmentVariablesRow>();
                let r = all.into_iter().find(|r| r.name == name)?;
                let now = r.value;
                Some(match now.is_empty() {
                    _ if r.secret => "This replaces the current value, which may be a password or key.".into(),
                    true => "This variable already exists, and is empty.".into(),
                    // A path can be thousands of letters long. Its start is enough to know it by.
                    false if now.chars().count() > 120 => {
                        let start: String = now.chars().take(100).collect();
                        format!("This replaces the current value, “{start}…”.")
                    }
                    false => format!("This replaces the current value, “{now}”."),
                })
            }
            Action::ProfilesSave => {
                let all = self.metrics.table::<ProfilesSavedRow>();
                all.iter().any(|r| r.name == name).then(|| "This replaces the profile with the same name.".into())
            }
            _ => None,
        }
    }

    /// What the keys typed for a shortcut or a Compose sequence do already, unless they are its own.
    pub fn taken_keys(&self, dialog: &Dialog) -> Option<String> {
        let (Target::Run(call), Step::Asking | Step::Missing) = (&dialog.target, &dialog.step) else { return None };
        let field = dialog.fields.iter().find(|field| field.name == "keys")?;
        let typed = self.typed(&field.key());
        let is_own = |keys: &str| call.args.iter().any(|(name, was)| *name == "was" && *was == *keys);
        if matches!(call.action, Action::InputAddCompose | Action::InputChangeCompose) {
            let keys = pages::sequence(typed);
            // One key alone begins many, and more are to come.
            if keys.len() < 2 {
                return None;
            }
            let rows = self.metrics.table::<InputComposeRow>().into_iter().filter(|r| !is_own(&r.keys));
            // Where one begins another, only one of them can work.
            let meets = |r: &InputComposeRow| r.keys.split(' ').zip(&keys).all(|(there, here)| there == here);
            let taken = rows.into_iter().find(meets)?;
            let text = taken.text.trim_end_matches('.');
            return Some(match taken.keys == keys.join(" ") {
                true => format!("The keys {} already type {text}.", taken.keys),
                false => format!("The keys overlap with {}, which type {text}.", taken.keys),
            });
        }
        if !dialog.is_for_a_shortcut() {
            return None;
        }
        let keys = pages::combination(typed)?;
        if is_own(&keys) {
            return None;
        }
        // Those of a mode, such as resizing, have its name in their key.
        let taken = self.metrics.table::<KeysShortcutsRow>().into_iter().find(|r| r.id == keys)?;
        Some(format!("{keys} is in use already: {}.", taken.does.trim_end_matches('.')))
    }

    /// Does what the open dialog is about.
    pub fn accept(&mut self) {
        let Some(Overlay::Dialog(mut dialog)) = self.overlay.take() else {
            return;
        };
        if matches!(dialog.step, Step::Sent(_)) {
            self.overlay = Some(Overlay::Dialog(dialog));
            return;
        }
        if let Some(missing) = dialog.fields.iter().find(|field| self.lacks(field)) {
            self.field(&missing.key()).focused = true;
            dialog.step = Step::Missing;
            self.overlay = Some(Overlay::Dialog(dialog));
            return;
        }
        // Nothing to do, which may ask for a password.
        if self.unchanged(&dialog) {
            self.overlay = Some(Overlay::Dialog(dialog));
            return self.dismiss();
        }
        let mut given = Vec::new();
        for field in &dialog.fields {
            let text = self.typed(&field.key()).to_string();
            // A password may begin with a space. A key that was copied with one doesn't.
            let text = if field.name == "password" { text } else { text.trim().to_string() };
            if !text.is_empty() {
                given.push((field.name, text));
            }
        }
        // When a reminder comes is typed like any other time.
        if let Some((name, text)) = given.iter_mut().find(|(name, _)| *name == "time") {
            match scale::reminder(text) {
                Ok(when) => *text = when,
                Err(why) => {
                    self.field(&dialog.fields[0].key()).focused = true;
                    dialog.step = Step::Refused(why, Some(*name));
                    self.overlay = Some(Overlay::Dialog(dialog));
                    return;
                }
            }
        }
        let key = match &dialog.target {
            Target::Run(call) => {
                let call = given.into_iter().fold(call.clone(), |call, (name, text)| call.with(name, text));
                // Saving never replaces a profile by itself, and here that was said.
                let call = match call.action {
                    Action::ProfilesSave if self.replaces.is_some() => Call { action: Action::ProfilesUpdate, ..call },
                    _ => on_file(call),
                };
                match call.action {
                    Action::EnvironmentSet | Action::EnvironmentRemove => self.change_variable(&call),
                    Action::AppsAddTerminal | Action::AppsAddWeb => self.add_app(&call),
                    Action::KeysAddShortcut | Action::KeysChangeShortcut | Action::KeysRemoveShortcut => {
                        self.change_shortcut(&call);
                    }
                    Action::InputAddCompose | Action::InputChangeCompose | Action::InputRemoveCompose => {
                        self.change_sequence(&call);
                    }
                    Action::OmafileUse => self.run_on_file(&call),
                    Action::NotificationsAddReminder => {
                        let there = self.metrics.table::<NotificationsRemindersRow>();
                        self.reminded = there.into_iter().map(|r| r.unit).collect();
                        self.metrics.run(&call);
                    }
                    // What a switch does can be taken back as if it hadn't asked.
                    _ if dialog.fields.is_empty() => self.run(&call),
                    _ => self.metrics.run(&call),
                }
                call.key()
            }
            Target::Level(lever) => {
                let Some((_, text)) = given.pop() else { return };
                match scale::typed(lever.metric, &text) {
                    Ok(to) => {
                        let lever = lever.clone();
                        self.set_level(&lever, to);
                        lever.call(to).key()
                    }
                    Err(why) => {
                        self.field(&dialog.fields[0].key()).focused = true;
                        dialog.step = Step::Refused(why, Some(dialog.fields[0].name));
                        self.overlay = Some(Overlay::Dialog(dialog));
                        return;
                    }
                }
            }
            Target::Set(metric) => {
                // One that has to have something wasn't accepted without.
                let text = given.pop().map(|(_, text)| text).unwrap_or_default();
                let value = match metric.kind() {
                    Kind::Level => scale::typed(*metric, &text).map(Value::Number),
                    _ => Ok(Value::Text(text)),
                };
                match value {
                    Ok(value) => self.metrics.set(*metric, value),
                    Err(why) => {
                        self.field(&dialog.fields[0].key()).focused = true;
                        dialog.step = Step::Refused(why, Some(dialog.fields[0].name));
                        self.overlay = Some(Overlay::Dialog(dialog));
                        return;
                    }
                }
                metric.name().to_string()
            }
        };
        self.sent = dialog.fields.iter().map(|field| (field.key(), self.field(&field.key()).clone())).collect();
        // A plain question is answered. What was typed may have to be typed differently.
        if !dialog.fields.is_empty() {
            dialog.step = Step::Sent(key);
            self.overlay = Some(Overlay::Dialog(dialog));
        }
    }
}

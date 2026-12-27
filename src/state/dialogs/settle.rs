//! What becomes of a dialog once atmosd has answered.

use std::path::Path;

use super::field::Field;
use super::{Dialog, Overlay, Step, Target};
use crate::metrics::{Action, Metric, UNSENT, Work};
use crate::pages;
use crate::state::AppState;
use crate::state::visits::Added;

impl AppState {
    /// Once it is known what a settings file would change, asks whether to do so. Says whether anything changed.
    pub fn settle_check(&mut self) -> bool {
        let Some(call) = &self.form.checking else { return false };
        let key = call.key();
        let differs = match self.metrics.work(&key) {
            Some(Work::Busy) => return false,
            Some(Work::Done(differs)) => differs.clone(),
            // Its row or its dialog tells why.
            _ => {
                self.form.checking = None;
                return false;
            }
        };
        let Some(call) = self.form.checking.take() else { return false };
        if differs.is_empty() {
            self.metrics.finish(&key, "Nothing in this file would change your settings.");
            return true;
        }
        self.metrics.forget(&key);
        let file = call.args.iter().find(|(name, _)| *name == "file").and_then(|(_, file)| file.as_str());
        let file = Path::new(file.unwrap_or_default()).file_name().unwrap_or_default().to_string_lossy();
        // The path may have been typed. The keyboard would stay in that field.
        self.dismiss();
        self.ask(Dialog {
            title: format!("Load the settings from {file}?"),
            body: format!("{} You can undo all of it with Ctrl + Z.", pages::file_would_change(&differs)),
            fields: Vec::new(),
            button: "Load".into(),
            danger: false,
            target: Target::Run(call.with("check", false)),
            step: Step::Asking,
        });
        true
    }

    /// Whether a refusal is about what was typed in this field: "a name is ...", "the password is
    /// incorrect", or that name itself, also as in "no network called ... is in range" and "access to
    /// ~/a was denied" for a file there.
    fn is_about(&self, reason: &str, field: &Field) -> bool {
        let called = if field.label.is_empty() { "name" } else { field.label }.to_lowercase();
        let typed = self.typed(&field.key()).trim();
        let said = format!("{reason} ");
        // A path, and the folders that it is in.
        let path = Path::new(if typed.contains('/') { typed } else { "" });
        let mut within = path.ancestors().filter(|part| part.components().count() > 1);
        let begins = |with: &str| reason.strip_prefix(with).is_some_and(|rest| rest.starts_with(' '));
        begins(&format!("a {called}"))
            || begins(&format!("the {called}"))
            || (field.name == "file" && begins("choose"))
            || (!field.secret
                && !typed.is_empty()
                && (begins(typed)
                    || said.contains(&format!(" called {typed} "))
                    || within.any(|part| said.contains(&format!(" {} ", part.display())))))
    }

    /// Closes the open dialog once what it asked for is done, or has it say why it isn't. Says
    /// whether anything changed.
    pub fn settle_dialog(&mut self) -> bool {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return false };
        if matches!(&dialog.step, Step::Refused(why, _) if why == UNSENT[0]) && self.metrics.lost().is_none() {
            if let Some(Overlay::Dialog(dialog)) = &mut self.overlay {
                dialog.step = Step::Refused(UNSENT[1].into(), None);
            }
            return true;
        }
        let Step::Sent(key) = &dialog.step else { return false };
        match self.metrics.work(key) {
            Some(Work::Busy) => return false,
            Some(Work::Failed(reason)) => {
                let about = dialog.fields.iter().find(|field| self.is_about(reason, field));
                // Whoever is in a field already, as in the password that was wrong, stays there.
                let is_in = |field: &&Field| self.form.fields.get(&field.key()).is_some_and(|edit| edit.focused);
                let to = about.or(dialog.fields.iter().find(is_in)).or(dialog.fields.first()).map(Field::key);
                let step = Step::Refused(reason.clone(), about.map(|field| field.name));
                let all: Vec<_> = dialog.fields.iter().map(Field::key).collect();
                if let Some(Overlay::Dialog(dialog)) = &mut self.overlay {
                    dialog.step = step;
                }
                self.form.sent.clear();
                self.scroll.to = Some("problem".into());
                for key in all {
                    let focused = Some(&key) == to.as_ref();
                    self.field(&key).focused = focused;
                }
            }
            // It was called off, as at the prompt for the password. What was typed can be sent again.
            None => {
                if let Some(Overlay::Dialog(dialog)) = &mut self.overlay {
                    dialog.step = Step::Asking;
                }
                self.form.sent.clear();
            }
            Some(Work::Done(_) | Work::Partly(_)) => {
                let added = self.adds(dialog);
                self.dismiss();
                self.arrival.added = added;
            }
        }
        true
    }

    /// What a dialog adds to a list of its page, by the name typed in it.
    fn adds(&self, dialog: &Dialog) -> Option<Added> {
        let Target::Run(call) = &dialog.target else { return None };
        let table = match call.action {
            Action::AppsAddTerminal | Action::AppsAddWeb => Metric::AppsInstalled,
            Action::EnvironmentSet => Metric::EnvironmentVariables,
            Action::InputAddCompose => Metric::InputCompose,
            Action::KeysAddShortcut => Metric::KeysShortcuts,
            Action::NotificationsAddReminder => Metric::NotificationsReminders,
            Action::ProfilesSave => Metric::ProfilesSaved,
            _ => return None,
        };
        let titled = match call.action {
            Action::InputAddCompose => "text",
            Action::NotificationsAddReminder => "message",
            _ => "name",
        };
        let had = (call.action == Action::NotificationsAddReminder).then(|| self.form.reminded.clone());
        let field = dialog.fields.iter().find(|field| field.name == titled)?;
        let name = self.typed(&field.key()).trim().to_string();
        let keys = dialog.fields.iter().find(|field| field.name == "keys").map(|field| self.typed(&field.key()));
        let key = keys.and_then(|typed| match call.action {
            Action::InputAddCompose => Some(pages::sequence(typed).join(" ")),
            _ => pages::combination(typed),
        });
        let (list, by) = (format!("list {}", table.name()), call.key());
        Some(Added { list, name, key, had, by, new: self.form.replaces.is_none(), until: None })
    }
}

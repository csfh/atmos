//! What is asked first: dialogs, their fields, and files to choose.

mod accept;
mod field;
mod files;
mod settle;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use rune::TextEdit;

pub use field::Field;
pub use files::Asks;

use super::AppState;
use super::levels::Lever;
use crate::metrics::{Action, Call, Metric};
use crate::pages;
use crate::phrases::mid_sentence;
use files::instead_of_picker;

/// What lies over the page.
#[derive(Clone, Debug)]
pub enum Overlay {
    /// The options of the picker with this key.
    Menu(String),
    Dialog(Dialog),
}

/// Asks before something is done, for a confirmation or for what it needs to know.
#[derive(Clone, Debug)]
pub struct Dialog {
    pub title: String,
    pub body: String,
    pub fields: Vec<Field>,
    pub button: String,
    /// It can't be undone.
    pub danger: bool,
    pub target: Target,
    pub step: Step,
}

/// How far a dialog with fields has come. It stays open until what it asked for has worked.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Step {
    #[default]
    Asking,
    /// It was accepted with something missing, which it points out.
    Missing,
    /// It waits for the change with this key.
    Sent(String),
    /// Why atmosd didn't do it.
    /// With the name of the field that it is about, if it is about one.
    Refused(String, Option<&'static str>),
}

#[derive(Clone, Debug)]
pub enum Target {
    /// Runs this with the fields as further arguments.
    Run(Call),
    /// Sets this to its only field.
    Set(Metric),
    /// The same for one display.
    Level(Lever),
}

impl Target {
    /// The slider that it is the value of.
    pub fn lever(&self) -> Option<Lever> {
        match self {
            Target::Level(lever) => Some(lever.clone()),
            Target::Set(metric) => metric.range().map(|_| Lever::from(*metric)),
            Target::Run(_) => None,
        }
    }
}

/// How the title begins of a dialog that changes one thing.
pub const CHANGE: &str = "Change ";

impl Dialog {
    /// What it changes, if its title says that.
    pub fn changes(&self) -> Option<&str> {
        self.title.strip_prefix(CHANGE)
    }

    /// Whether the keys asked for are those of a shortcut of the desktop.
    pub(super) fn is_for_a_shortcut(&self) -> bool {
        let shortcut = [Action::KeysAddShortcut, Action::KeysChangeShortcut];
        matches!(&self.target, Target::Run(call) if shortcut.contains(&call.action))
    }
}

/// What is typed and chosen before something is done.
#[derive(Default)]
pub struct Form {
    /// The button that the open dialog belongs to, if a menu led to it.
    pub asked_by: Option<String>,
    /// The desktop's dialog for a file or a folder is open. There is only one at a time.
    pub choosing: bool,
    /// What needs a file before it is done, and what to call that, until the dialog for it opens.
    pub wants_file: Option<(String, Asks, Call)>,
    /// The settings file that is looked at, to say what it would change before it does.
    pub checking: Option<Call>,
    /// Text being typed, by field.
    pub fields: BTreeMap<String, TextEdit>,
    /// The fields of a dialog as they were sent, passwords too, until it has an answer.
    pub sent: Vec<(String, TextEdit)>,
    /// The reminders that were there when another was asked for.
    pub reminded: Vec<String>,
    /// What is said of the thing that the open dialog would replace. It is looked up as its name is
    /// typed, not later, when the list has the new one.
    pub replaces: Option<String>,
}

impl AppState {
    pub fn ask(&mut self, dialog: Dialog) {
        for (i, field) in dialog.fields.iter().enumerate() {
            let mut edit = TextEdit::new(self.now(&dialog.target, field));
            // Typing replaces what is there, and an arrow key keeps it. Of a search path only a part is changed, and
            // all of it would be gone with one key.
            let kept = field.long && edit.text.chars().count() > Field::ONE_LINE;
            edit.set_selection(if kept { edit.text.len() } else { 0 }, edit.text.len());
            if field.secret {
                edit = edit.secure();
            }
            edit.focused = i == 0;
            self.form.fields.insert(field.key(), edit);
        }
        self.form.replaces = self.replaced(&dialog);
        self.form.asked_by = None;
        self.overlay = Some(Overlay::Dialog(dialog));
    }

    /// Whether a press outside a dialog would lose something: what was typed in it, or the question
    /// it asks. Those want an answer.
    pub fn wants_answer(&self, dialog: &Dialog) -> bool {
        let typed = |field: &Field| self.typed(&field.key()) != self.now(&dialog.target, field);
        dialog.fields.is_empty() || dialog.fields.iter().any(typed)
    }

    /// A press outside what lies over the page closes it, unless it wants an answer.
    pub fn press_outside(&mut self) {
        if !matches!(&self.overlay, Some(Overlay::Dialog(dialog)) if self.wants_answer(dialog)) {
            self.dismiss();
        }
    }

    pub fn dismiss(&mut self) {
        self.form.sent.clear();
        if let Some(Overlay::Dialog(dialog)) = self.overlay.take() {
            for field in &dialog.fields {
                self.form.fields.remove(&field.key());
            }
            // Under the name of something new no row looks for how it went, so a toast tells it.
            if let (Step::Sent(key), Target::Run(call)) = (dialog.step, dialog.target)
                && key != call.key()
            {
                self.toasts.left.insert(key, self.active_hub);
            }
        }
    }

    /// Asks for another text.
    pub fn ask_text(&mut self, metric: Metric, label: &str) {
        let (title, body) = match pages::is_folder(metric) {
            // Its label is a sentence already: "Save screenshots in".
            true => (label.into(), instead_of_picker("the path of a folder, for example `~/Pictures`")),
            false => (format!("{CHANGE}{}", mid_sentence(label)), pages::hint(metric).into()),
        };
        self.ask(Dialog {
            title,
            body,
            fields: vec![Field { optional: pages::may_be_empty(metric), ..Field::titled("value") }],
            button: "Change".into(),
            danger: false,
            target: Target::Set(metric),
            step: Step::Asking,
        });
    }
}

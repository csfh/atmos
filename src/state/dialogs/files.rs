//! Choosing files and folders, with the desktop's own dialog or by typing a path.

use rune::TextEdit;
use serde_json::{Value as Json, json};

use super::field::Field;
use super::{Dialog, Step, Target};
use crate::metrics::{Action, Call, Chosen, Metric, Value};
use crate::state::AppState;

/// Which file a button asks for before it does anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asks {
    /// One to read, with the kinds it may be.
    Open(&'static [&'static str]),
    /// One to write, with the name to suggest.
    Save(&'static str),
}

/// What a file or a folder is chosen for, with the title of the dialog.
pub enum Chooses {
    /// Another folder for a setting.
    Folder(Metric, String),
    /// The file for a call.
    File(String, Asks, Call),
}

impl AppState {
    /// Runs a call that may be on a file. A settings file is only looked at first: see
    /// [`AppState::settle_check`].
    pub(super) fn run_on_file(&mut self, call: &Call) {
        if call.action == Action::OmafileUse && call.args.contains(&("check", true.into())) {
            self.form.checking = Some(call.clone());
        }
        self.run(call);
    }

    /// Asks for another folder with the desktop's own dialog. Without one it is typed.
    pub fn choose_folder(&mut self, metric: Metric, label: &str) {
        let now = self.metrics.text(metric).unwrap_or_default();
        let dialog = json!({"kind": "folder", "title": label, "from": now});
        self.choose(Chooses::Folder(metric, label.into()), &dialog);
    }

    /// Asks for a file with the desktop's own dialog, then runs `call` on it. Without one its path is typed.
    pub fn with_file(&mut self, title: &str, asks: Asks, call: Call) {
        let dialog = match asks {
            Asks::Open(kinds) => json!({"kind": "open", "title": title, "endings": kinds}),
            Asks::Save(name) => json!({"kind": "save", "title": title, "name": name}),
        };
        self.choose(Chooses::File(title.into(), asks, call), &dialog);
    }

    fn choose(&mut self, what: Chooses, dialog: &Json) {
        if self.form.choosing.is_none() {
            self.form.choosing = Some(what);
            self.metrics.choose(dialog);
        }
    }

    /// Goes on once the dialog for a file or a folder is over. Says whether anything changed.
    pub fn settle_file(&mut self) -> bool {
        let Some(chosen) = self.metrics.file() else { return false };
        let Some(what) = self.form.choosing.take() else { return false };
        match (chosen, what) {
            (Chosen::Nothing, _) => return false,
            (Chosen::Path(folder), Chooses::Folder(metric, _)) => {
                if self.metrics.text(metric) != Some(&folder) {
                    self.metrics.set(metric, Value::Text(folder));
                }
            }
            (Chosen::Path(file), Chooses::File(_, _, call)) => self.run_on_file(&on_file(call.with("file", file))),
            (Chosen::NoDialog, Chooses::Folder(metric, label)) => self.ask_text(metric, &label),
            (Chosen::NoDialog, Chooses::File(title, asks, call)) => self.ask_path(&title, asks, call),
            (Chosen::Failed(why), Chooses::Folder(metric, _)) => self.metrics.fail(metric.name(), why),
            (Chosen::Failed(why), Chooses::File(_, _, call)) => self.metrics.fail(&call.key(), why),
        }
        true
    }

    /// Has the path of a file typed, then runs `call` on it.
    fn ask_path(&mut self, title: &str, asks: Asks, call: Call) {
        let (button, path, what) = match asks {
            Asks::Open(kinds) => {
                let example = kinds.first().map_or(String::new(), |kind| format!(", for example `~/example.{kind}`"));
                let what = if kinds.is_empty() { "the file".into() } else { format!("a {} file", endings(kinds)) };
                ("Use file", String::new(), format!("the path of {what}{example}"))
            }
            Asks::Save(name) => ("Save", format!("~/{name}"), "where to save the file".into()),
        };
        let field = Field::new("file", "Path");
        let key = field.key();
        self.ask(Dialog {
            title: title.into(),
            body: instead_of_picker(&what),
            fields: vec![field],
            button: button.into(),
            danger: false,
            target: Target::Run(call),
            step: Step::Asking,
        });
        let edit = self.field(&key);
        *edit = TextEdit::new(path);
        edit.set_selection(0, edit.text.len());
        edit.focused = true;
    }
}

/// A call on the file that was chosen for it. Before a settings file changes anything, it is only looked at.
pub(super) fn on_file(call: Call) -> Call {
    let asked = call.args.iter().any(|(name, _)| *name == "check");
    if call.action == Action::OmafileUse && !asked { call.with("check", true) } else { call }
}

/// Why something is typed that is chosen otherwise.
pub(super) fn instead_of_picker(what: &str) -> String {
    format!("The desktop's file picker didn't open. Enter {what}.")
}

/// The kinds of files that fit, in a sentence: ".png, .jpg, or .webp".
fn endings(kinds: &[&str]) -> String {
    let all: Vec<_> = kinds.iter().map(|kind| format!(".{kind}")).collect();
    match all.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, [first])) => format!("{first} or {last}"),
        Some((last, others)) => format!("{}, or {last}", others.join(", ")),
        None => String::new(),
    }
}

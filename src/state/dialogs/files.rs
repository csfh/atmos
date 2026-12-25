//! Choosing files and folders, with the desktop's own dialog or by typing a path.

use std::path::Path;

use rune::{FileDialogOptions, TextEdit, Tx};

use super::field::Field;
use super::{Dialog, Step, Target};
use crate::metrics::{Action, Call, Metric, Value};
use crate::state::AppState;

/// Which file a button asks for before it does anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asks {
    /// One to read, with the kinds it may be.
    Open(&'static [&'static str]),
    /// One to write, with the name to suggest.
    Save(&'static str),
}

impl AppState {
    /// Runs a call on the file that was chosen for it. A settings file is only looked at first: see
    /// [`AppState::settle_check`].
    pub(super) fn run_on_file(&mut self, call: &Call) {
        if call.action == Action::OmafileUse && call.args.contains(&("check", true.into())) {
            self.checking = Some(call.clone());
        } else if call.action == Action::OmafileUse {
            let file = call.args.iter().find(|(name, _)| *name == "file").and_then(|(_, file)| file.as_str());
            let file = Path::new(file.unwrap_or_default()).file_name().unwrap_or_default().to_string_lossy();
            return self.use_settings(call, &format!("file {file}"));
        }
        if call.action == Action::HooksAdd {
            return self.add_hook(call);
        }
        self.metrics.run(call);
    }

    /// Asks for another folder with the desktop's own dialog. Without one it is typed.
    pub fn choose_folder(&mut self, metric: Metric, label: &str, tx: &mut Tx) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        let now = self.metrics.text(metric).unwrap_or_default().to_string();
        // One that is gone, or not made yet, is looked for from where it would be.
        let near = Path::new(&now).ancestors().find(|dir| dir.is_dir()).map(Path::to_path_buf);
        let options = FileDialogOptions { title: label.into(), directory: near, ..FileDialogOptions::default() };
        let label = label.to_string();
        tx.open_folder(options, move |s: &mut AppState, chosen, _: &mut Tx| {
            s.choosing = false;
            match chosen {
                Ok(Some(folder)) => match folder.to_str() {
                    Some(folder) if s.metrics.text(metric) == Some(folder) => {}
                    Some(folder) => s.metrics.set(metric, Value::Text(folder.into())),
                    None => s.metrics.fail(metric.name(), "the name of that folder can't be read".into()),
                },
                Ok(None) => {}
                Err(_) => s.ask_text(metric, &label),
            }
        });
    }

    /// Asks for a file with the desktop's own dialog, then runs `call` on it. Without one its path is
    /// typed.
    pub fn with_file(&mut self, title: &str, asks: Asks, call: Call, tx: &mut Tx) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        let mut options = FileDialogOptions { title: title.into(), ..FileDialogOptions::default() };
        let title = title.to_string();
        let answer = move |s: &mut AppState, chosen: rune::FileDialogResult, _: &mut Tx| {
            s.choosing = false;
            match chosen {
                Ok(Some(path)) => match path.to_str() {
                    Some(path) => s.run_on_file(&on_file(call.clone().with("file", path))),
                    None => s.metrics.fail(&call.key(), "the name of that file can't be read".into()),
                },
                Ok(None) => {}
                Err(_) => s.ask_path(&title, asks, call.clone()),
            }
        };
        match asks {
            Asks::Open(kinds) => {
                // The dialog tells IMG_1.JPG from IMG_1.jpg.
                let loud: Vec<_> = kinds.iter().map(|kind| kind.to_uppercase()).collect();
                let all: Vec<_> = kinds.iter().copied().chain(loud.iter().map(String::as_str)).collect();
                if !all.is_empty() {
                    options = options.filter("Files", &all);
                }
                tx.open_file(options, answer);
            }
            Asks::Save(name) => {
                options.file_name = Some(name.into());
                tx.save_file(options, answer);
            }
        }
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

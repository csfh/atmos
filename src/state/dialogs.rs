//! What is asked first: dialogs, their fields, and files to choose.

use std::path::Path;

use rune::{FileDialogOptions, TextEdit, Tx};

use super::AppState;
use super::levels::Lever;
use super::visits::Added;
use crate::metrics::{
    Action, Call, EnvironmentVariablesRow, InputComposeRow, KeysShortcutsRow, Kind, Metric, NotificationsRemindersRow,
    ProfilesSavedRow, UNSENT, Value, Work,
};
use crate::pages::{self};
use crate::scale::{self, Scale};
use crate::ui::kit::mid_sentence;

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

#[derive(Clone, PartialEq, Debug)]
pub struct Field {
    /// The argument it fills.
    pub name: &'static str,
    /// Empty when the title of its dialog is its name.
    pub label: &'static str,
    pub secret: bool,
    /// It may be left empty, and is then left out.
    pub optional: bool,
    /// It can be long, and is read letter by letter.
    pub long: bool,
    /// Whether it is a secret is told by the name that is typed beside it.
    pub named: bool,
    /// Shown while it is empty, where its label doesn't say enough.
    pub example: &'static str,
}

impl Field {
    /// What a long one has room for in one line.
    const ONE_LINE: usize = 48;

    pub const fn new(name: &'static str, label: &'static str) -> Field {
        Field { name, label, secret: false, optional: false, long: false, named: false, example: "" }
    }

    /// The only thing its dialog is about, which the title names.
    pub const fn titled(name: &'static str) -> Field {
        Field::new(name, "")
    }

    pub const fn secret(mut self) -> Field {
        self.secret = true;
        self
    }

    pub const fn optional(mut self) -> Field {
        self.optional = true;
        self
    }

    pub const fn long(mut self) -> Field {
        self.long = true;
        self
    }

    pub const fn named(mut self) -> Field {
        self.named = true;
        self
    }

    pub const fn example(mut self, example: &'static str) -> Field {
        self.example = example;
        self
    }

    /// Where its text is while the dialog is open.
    pub fn key(&self) -> String {
        format!("dialog-{}", self.name)
    }
}

/// Whether a variable of this name may hold a password or key. atmosd hides the value of one by the same names.
fn may_be_secret(name: &str) -> bool {
    const WITHIN: [&str; 10] = [
        "token",
        "secret",
        "passw",
        "passphrase",
        "apikey",
        "api_key",
        "accesskey",
        "access_key",
        "credential",
        "private",
    ];
    const LAST: [&str; 5] = ["_key", "_pass", "_pwd", "_pat", "_auth"];
    let name = name.to_ascii_lowercase();
    WITHIN.iter().any(|part| name.contains(part)) || LAST.iter().any(|end| name.ends_with(end))
}

/// Which file a button asks for before it does anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asks {
    /// One to read, with the kinds it may be.
    Open(&'static [&'static str]),
    /// One to write, with the name to suggest.
    Save(&'static str),
}

impl Dialog {
    /// Whether the keys asked for are those of a shortcut of the desktop.
    pub(super) fn is_for_a_shortcut(&self) -> bool {
        let shortcut = [Action::KeysAddShortcut, Action::KeysChangeShortcut];
        matches!(&self.target, Target::Run(call) if shortcut.contains(&call.action))
    }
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
            self.fields.insert(field.key(), edit);
        }
        self.replaces = self.replaced(&dialog);
        self.asked_by = None;
        self.overlay = Some(Overlay::Dialog(dialog));
    }

    /// What a field of a dialog is about to change: the value of the setting, or what the call has
    /// for it already.
    fn now(&self, target: &Target, field: &Field) -> String {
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
    fn replaced(&self, dialog: &Dialog) -> Option<String> {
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

    /// Runs a call on the file that was chosen for it. A settings file is only looked at first: see
    /// [`AppState::settle_check`].
    fn run_on_file(&mut self, call: &Call) {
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

    /// Once it is known what a settings file would change, asks whether to do so. Says whether anything changed.
    pub fn settle_check(&mut self) -> bool {
        let Some(call) = &self.checking else { return false };
        let key = call.key();
        let differs = match self.metrics.work(&key) {
            Some(Work::Busy) => return false,
            Some(Work::Done(differs)) => differs.clone(),
            // Its row or its dialog tells why.
            _ => {
                self.checking = None;
                return false;
            }
        };
        let Some(call) = self.checking.take() else { return false };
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
                let is_in = |field: &&Field| self.fields.get(&field.key()).is_some_and(|edit| edit.focused);
                let to = about.or(dialog.fields.iter().find(is_in)).or(dialog.fields.first()).map(Field::key);
                let step = Step::Refused(reason.clone(), about.map(|field| field.name));
                let all: Vec<_> = dialog.fields.iter().map(Field::key).collect();
                if let Some(Overlay::Dialog(dialog)) = &mut self.overlay {
                    dialog.step = step;
                }
                self.sent.clear();
                self.scroll_to = Some("problem".into());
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
                self.sent.clear();
            }
            Some(Work::Done(_) | Work::Partly(_)) => {
                let added = self.adds(dialog);
                self.dismiss();
                self.added = added;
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
        let had = (call.action == Action::NotificationsAddReminder).then(|| self.reminded.clone());
        let field = dialog.fields.iter().find(|field| field.name == titled)?;
        let name = self.typed(&field.key()).trim().to_string();
        let keys = dialog.fields.iter().find(|field| field.name == "keys").map(|field| self.typed(&field.key()));
        let key = keys.and_then(|typed| match call.action {
            Action::InputAddCompose => Some(pages::sequence(typed).join(" ")),
            _ => pages::combination(typed),
        });
        let (list, by) = (format!("list {}", table.name()), call.key());
        Some(Added { list, name, key, had, by, new: self.replaces.is_none(), until: None })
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

    /// Takes the number in the open dialog some steps of its slider up or down, to be typed over. False if
    /// it asks for something else.
    pub fn step_value(&mut self, steps: f64) -> bool {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return false };
        let metric = match &dialog.target {
            Target::Set(metric) if metric.kind() == Kind::Level => *metric,
            Target::Level(lever) => lever.metric,
            _ => return false,
        };
        let Some(field) = dialog.fields.first() else { return false };
        if !matches!(dialog.step, Step::Sent(_)) {
            let (key, had) = (field.key(), self.now(&dialog.target, field));
            // From what it is now if there is no number.
            let from = scale::read(metric, self.typed(&key)).or_else(|| scale::read(metric, &had));
            let scale = Scale::of(metric);
            let to = scale.stepped(from.unwrap_or(scale.min), steps);
            let edit = self.field(&key);
            edit.set_selection(0, edit.text.len());
            edit.insert(&pages::write(metric, &Value::Number(to)));
            edit.set_selection(0, edit.text.len());
            self.reconsider();
        }
        true
    }

    /// Something is typed in the open dialog, so it takes back why it was refused. While what it
    /// asked for is under way it stays as it was sent: a change would be lost with the dialog.
    pub fn reconsider(&mut self) {
        if let Some(Overlay::Dialog(Dialog { step: Step::Sent(_), .. })) = &self.overlay {
            for (key, sent) in self.sent.clone() {
                let field = self.field(&key);
                let focused = std::mem::replace(field, sent).focused;
                field.focused = focused;
            }
            return;
        }
        if let Some(Overlay::Dialog(Dialog { step: step @ Step::Refused(..), .. })) = &mut self.overlay {
            *step = Step::Asking;
        }
        if let Some(Overlay::Dialog(dialog)) = &self.overlay {
            self.replaces = self.replaced(dialog);
        }
        self.hide_named();
    }

    /// Hides what is typed as the value of something that is called like a password or a key.
    fn hide_named(&mut self) {
        let secret = may_be_secret(self.typed("dialog-name").trim());
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return };
        let Some(field) = dialog.fields.iter_mut().find(|field| field.named && field.secret != secret) else { return };
        // Dots have one line.
        (field.secret, field.long) = (secret, !secret);
        let key = field.key();
        self.field(&key).set_secure(secret);
    }

    /// Takes the ends of lines out of a field that wraps. They come with what is pasted, and a value has one line.
    pub fn one_line(&mut self, key: &str) {
        let edit = self.field(key);
        let whole = |text: &str| text.replace(['\r', '\n'], "");
        if edit.text.contains(['\r', '\n']) {
            let (at, text) = (whole(&edit.text[..edit.range().1]).len(), whole(&edit.text));
            let focused = edit.focused;
            *edit = TextEdit::new(text);
            edit.set_selection(at, at);
            edit.focused = focused;
        }
    }

    pub fn dismiss(&mut self) {
        self.sent.clear();
        if let Some(Overlay::Dialog(dialog)) = self.overlay.take() {
            for field in &dialog.fields {
                self.fields.remove(&field.key());
            }
            // Under the name of something new no row looks for how it went, so a toast tells it.
            if let (Step::Sent(key), Target::Run(call)) = (dialog.step, dialog.target)
                && key != call.key()
            {
                self.left.insert(key, self.active_hub);
            }
        }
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

    /// Asks for another text.
    pub fn ask_text(&mut self, metric: Metric, label: &str) {
        let (title, body) = match pages::is_folder(metric) {
            // Its label is a sentence already: "Save screenshots in".
            true => (label.into(), instead_of_picker("the path of a folder, for example `~/Pictures`")),
            false => (format!("Change {}", mid_sentence(label)), pages::hint(metric).into()),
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
fn on_file(call: Call) -> Call {
    let asked = call.args.iter().any(|(name, _)| *name == "check");
    if call.action == Action::OmafileUse && !asked { call.with("check", true) } else { call }
}

/// Why something is typed that is chosen otherwise.
fn instead_of_picker(what: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::may_be_secret;

    /// atmosd is tested with the same names.
    #[test]
    fn what_may_be_secret_is_known_by_its_name() {
        let all = include_str!("../../backend/internal/metrics/testdata/secrets.json");
        let all: serde_json::Value = serde_json::from_str(all).unwrap();
        let names = all["names"].as_array().unwrap();
        assert!(!names.is_empty() && names.iter().all(|name| may_be_secret(name.as_str().unwrap())), "{names:?}");
        for other in all["others"].as_array().unwrap() {
            assert!(!may_be_secret(other[0].as_str().unwrap()), "{other}");
        }
    }
}

//! The fields of a dialog, and typing in them.

use rune::TextEdit;

use super::{Dialog, Overlay, Step, Target};
use crate::metrics::{Kind, Value};
use crate::pages;
use crate::scale::{self, Scale};
use crate::state::AppState;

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
    pub(super) const ONE_LINE: usize = 48;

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
pub(super) fn may_be_secret(name: &str) -> bool {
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

impl AppState {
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
}

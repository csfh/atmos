//! The fields of a dialog, and typing in them.

use atmos_metrics::view::Field;
use rune::TextEdit;
use serde_json::{Map, Value as Json};

use super::{Dialog, Overlay, Step};
use crate::state::AppState;

/// What a long one has room for in one line.
const ONE_LINE: usize = 48;

/// Where the text of a field with this name is while its dialog is open.
pub fn field_key(name: &str) -> String {
    format!("dialog-{name}")
}

impl AppState {
    /// Puts what is there already in the fields of a dialog, and the keyboard in the first.
    pub(super) fn fill_fields(&mut self, dialog: &Dialog) {
        for (i, field) in dialog.asks.fields.iter().enumerate() {
            let mut edit = TextEdit::new(&field.now);
            // Typing replaces what is there, and an arrow key keeps it. Of a search path only a part is changed, and
            // all of it would be gone with one key.
            let kept = field.long && edit.text.chars().count() > ONE_LINE;
            edit.set_selection(if kept { edit.text.len() } else { 0 }, edit.text.len());
            if field.secret {
                edit = edit.secure();
            }
            edit.focused = i == 0;
            self.form.fields.insert(field_key(&field.name), edit);
        }
    }

    /// Whether a field of the open dialog shows dots, as what it holds may be a secret by the name typed beside it.
    pub fn is_hidden(&self, field: &Field) -> bool {
        field.secret || self.checked().and_then(|said| said.hidden.get(&field.name)).is_some_and(|hidden| *hidden)
    }

    /// Asks atmosd what there is to say of what is typed in the open dialog.
    pub(super) fn check_dialog(&mut self) {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return };
        if dialog.asks.fields.is_empty() {
            return;
        }
        let typed = |field: &Field| (field.name.clone(), Json::from(self.typed(&field_key(&field.name))));
        let typed: Map<_, _> = dialog.asks.fields.iter().map(typed).collect();
        let slider = dialog.slide.as_ref().map(|slide| (slide.into.as_str(), &slide.scale));
        self.feed.check(&dialog.asks, &dialog.does, slider, &typed.into());
    }

    /// Something is typed in the open dialog, so it takes back why it was refused. While what it
    /// asked for is under way it stays as it was sent: a change would be lost with the dialog.
    pub fn reconsider(&mut self) {
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return };
        if dialog.is_sent() {
            for (key, sent) in self.form.sent.clone() {
                let field = self.field(&key);
                let focused = std::mem::replace(field, sent).focused;
                field.focused = focused;
            }
            return;
        }
        if matches!(dialog.step, Step::Refused(..)) {
            dialog.step = Step::Asking;
        }
        self.check_dialog();
    }

    /// Hides what is typed beside the name of a password or a key, once atmosd has said that it may be one.
    pub(super) fn hide_named(&mut self) {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return };
        let named: Vec<_> = dialog.asks.fields.iter().filter(|field| field.named).cloned().collect();
        for field in named {
            let hidden = self.is_hidden(&field);
            self.field(&field_key(&field.name)).set_secure(hidden);
        }
    }

    /// Takes the number in the open dialog some steps of its slider up or down, to be typed over. False if
    /// it asks for something else.
    pub fn step_value(&mut self, steps: f64) -> bool {
        let Some(Overlay::Dialog(dialog)) = &self.overlay else { return false };
        let Some(slide) = dialog.slide.clone() else { return false };
        let Some(field) = dialog.asks.fields.first().filter(|_| !dialog.is_sent()) else { return true };
        let key = field_key(&field.name);
        // From what it is now if there is no number.
        let from = self.checked().and_then(|said| said.value).or(slide.value).unwrap_or(slide.scale.min);
        let to = slide.says(Some(slide.scale.stepped(from, steps)));
        self.type_over(&key, &to);
        self.reconsider();
        true
    }

    fn type_over(&mut self, key: &str, text: &str) {
        let edit = self.field(key);
        edit.set_selection(0, edit.text.len());
        edit.insert(text);
        edit.set_selection(0, edit.text.len());
    }

    /// Sets the level that is being typed to what it is unless somebody changes it.
    pub fn accept_usual(&mut self) {
        let Some(Overlay::Dialog(Dialog { asks, slide: Some(slide), .. })) = &self.overlay else { return };
        let (Some(usual), [field]) = (slide.scale.usual, &asks.fields[..]) else { return };
        let (key, says) = (field_key(&field.name), slide.says(Some(usual)));
        self.type_over(&key, &says);
        self.check_dialog();
        self.accept();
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

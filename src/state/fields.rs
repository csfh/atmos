//! The text fields of the window, and which one has the keyboard.

use rune::TextEdit;

use super::AppState;

impl AppState {
    /// Whether the keyboard is in a text.
    pub fn typing(&self) -> bool {
        self.search.field.focused || self.form.fields.values().any(|edit| edit.focused)
    }

    /// The text typed so far into the field with this key.
    pub fn typed(&self, key: &str) -> &str {
        self.form.fields.get(key).map_or("", |edit| edit.text.as_str())
    }

    pub fn field(&mut self, key: &str) -> &mut TextEdit {
        self.form.fields.entry(key.to_string()).or_insert_with(|| TextEdit::new(""))
    }

    /// Takes back what was typed into a field, to type something else.
    pub fn empty_field(&mut self, key: &str) {
        let edit = self.field(key);
        edit.clear();
        edit.focused = true;
    }

    /// Takes the keyboard out of all fields.
    pub fn leave_fields(&mut self) {
        self.form.fields.values_mut().chain([&mut self.search.field]).for_each(|edit| edit.focused = false);
    }

    /// Puts the keyboard in a field, after what is there.
    pub fn enter_field(&mut self, key: &str) {
        self.leave_fields();
        let edit = self.field(key);
        edit.set_selection(edit.text.len(), edit.text.len());
        edit.focused = true;
    }

    /// Selects what is in the fields that the keyboard isn't in. The one that it comes to with Tab is then
    /// typed over, as everywhere else.
    pub fn select_fields(&mut self) {
        for edit in self.form.fields.values_mut().chain([&mut self.search.field]).filter(|edit| !edit.focused) {
            edit.set_selection(0, edit.text.len());
        }
    }
}

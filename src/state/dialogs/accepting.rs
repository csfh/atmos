//! Doing what a dialog is about, once atmosd has said that it can be.

use atmos_protocol::view::{Checked, Field};

use super::{Dialog, Overlay, Step, field_key};
use crate::state::AppState;

impl AppState {
    /// Does what the open dialog is about. What was typed last may still be looked at: then that comes first.
    pub fn accept(&mut self) {
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return };
        if dialog.is_sent() {
            return;
        }
        if dialog.asks.fields.is_empty() {
            // A plain question is answered.
            let does = dialog.does.clone();
            self.overlay = None;
            return self.run(&does);
        }
        dialog.accepted = true;
        self.settle_check();
    }

    /// Goes on with the open dialog once atmosd has said what there is to say of it. Says whether it has.
    pub fn settle_check(&mut self) -> bool {
        let Some(said) = self.feed.checked().map(|said| said.cloned().map_err(String::from)) else { return false };
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return false };
        let accepted = std::mem::take(&mut dialog.accepted);
        self.hide_named();
        if accepted {
            match said {
                Ok(said) => self.send_dialog(&said),
                Err(why) => self.refuse(why, None),
            }
        }
        accepted
    }

    /// Asks for what the dialog is about, with what was typed, or points out what is wrong with that.
    fn send_dialog(&mut self, said: &Checked) {
        // Nothing to do, which may ask for a password.
        if said.same {
            return self.dismiss();
        }
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return };
        let Some(call) = &said.call else {
            let note = |field: &&Field| said.fields.get(&field.name).filter(|note| note.error);
            let Some(wrong) = dialog.asks.fields.iter().find(|field| note(field).is_some()).cloned() else { return };
            dialog.step = match note(&&wrong) {
                Some(note) if !note.lacks => Step::Refused(note.text.clone(), Some(wrong.name.clone())),
                _ => Step::Missing,
            };
            self.field(&field_key(&wrong.name)).focused = true;
            return;
        };
        // What was typed may have to be typed differently, so it stays until that has worked.
        dialog.step = Step::Sent(call.key.clone());
        let keys: Vec<_> = dialog.asks.fields.iter().map(|field| field_key(&field.name)).collect();
        self.form.sent = keys.into_iter().map(|key| (key.clone(), self.field(&key).clone())).collect();
        self.run(call);
    }

    /// Has the open dialog say why it can't be. Whoever is in a field already, as in the password that was wrong,
    /// stays there, unless it is about another.
    pub(super) fn refuse(&mut self, why: String, about: Option<&str>) {
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return };
        let Dialog { asks, step, .. } = &mut **dialog;
        let keys: Vec<_> = asks.fields.iter().map(|field| field_key(&field.name)).collect();
        let about = asks.fields.iter().find(|field| about == Some(field.name.as_str())).map(|field| field.name.clone());
        *step = Step::Refused(why, about.clone());
        let is_in = |key: &&String| self.form.fields.get(*key).is_some_and(|edit| edit.focused);
        let to = about.map(|name| field_key(&name)).or_else(|| keys.iter().find(is_in).or(keys.first()).cloned());
        self.form.sent.clear();
        self.scroll.to = Some("problem".into());
        for key in keys {
            let focused = Some(&key) == to.as_ref();
            self.field(&key).focused = focused;
        }
    }
}

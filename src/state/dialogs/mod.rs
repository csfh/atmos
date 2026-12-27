//! What is asked first: dialogs, their fields, and files to choose. What a dialog asks, and what there is to say of
//! what is typed in it, comes from atmosd.

mod accepting;
mod fields;
mod files;
mod settling;

use std::collections::BTreeMap;

use atmos_protocol::view::{self, Call, Checked, File, Slide};
use rune::TextEdit;

pub use fields::field_key;

use super::AppState;

/// What lies over the page.
#[derive(Clone, Debug)]
pub enum Overlay {
    /// The options of the picker with this key.
    Menu(String),
    Dialog(Box<Dialog>),
}

/// Asks before something is done, for a confirmation or for what it needs to know.
#[derive(Clone, Debug)]
pub struct Dialog {
    pub asks: view::Dialog,
    pub does: Call,
    /// The slider that a value is typed for.
    pub slide: Option<Box<Slide>>,
    pub step: Step,
    /// Accepted before atmosd has said what there is to say of the last letter.
    accepted: bool,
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
    Refused(String, Option<String>),
}

/// What is typed and chosen before something is done.
#[derive(Default)]
pub struct Form {
    /// The button that the open dialog belongs to, if a menu led to it.
    pub asked_by: Option<String>,
    /// What the desktop's dialog is open for: the file, and what is done with that. There is only one at a time.
    pub choosing: Option<(File, Call)>,
    /// Text being typed, by field.
    pub fields: BTreeMap<String, TextEdit>,
    /// The fields of a dialog as they were sent, passwords too, until it has an answer.
    pub sent: Vec<(String, TextEdit)>,
}

impl Dialog {
    /// Whether it waits for the change with this key, or has just heard why that failed.
    pub fn awaits(&self, key: &str) -> bool {
        matches!(&self.step, Step::Sent(sent) if sent == key)
    }

    pub fn is_sent(&self) -> bool {
        matches!(self.step, Step::Sent(_))
    }
}

impl AppState {
    /// Asks this before `does` is done.
    pub fn ask(&mut self, asks: &view::Dialog, does: &Call) {
        self.open_dialog(Dialog {
            asks: asks.clone(),
            does: does.clone(),
            slide: None,
            step: Step::Asking,
            accepted: false,
        });
    }

    /// Asks for the value of a slider, for one that is hard to hit or between its stops.
    pub fn ask_value(&mut self, slide: &Slide) {
        let Some(asks) = &slide.asks else { return };
        self.settle_nudge();
        self.note_focus(Some(&super::slider_key(slide)));
        self.open_dialog(Dialog {
            asks: asks.clone(),
            does: slide.does.clone(),
            slide: Some(Box::new(slide.clone())),
            step: Step::Asking,
            accepted: false,
        });
    }

    fn open_dialog(&mut self, dialog: Dialog) {
        self.fill_fields(&dialog);
        self.form.asked_by = None;
        self.overlay = Some(Overlay::Dialog(dialog.into()));
        self.feed.uncheck();
        self.check_dialog();
    }

    /// What there is to say of the open dialog, as of the last letter that atmosd has heard of.
    pub fn checked(&self) -> Option<&Checked> {
        self.feed.last_checked()
    }

    /// Whether a press outside a dialog would lose something: what was typed in it, or the question
    /// it asks. Those want an answer.
    pub fn wants_answer(&self, dialog: &Dialog) -> bool {
        let typed = |field: &view::Field| self.typed(&field_key(&field.name)) != field.now;
        dialog.asks.fields.is_empty() || dialog.asks.fields.iter().any(typed)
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
            for field in &dialog.asks.fields {
                self.form.fields.remove(&field_key(&field.name));
            }
            self.feed.uncheck();
        }
    }
}

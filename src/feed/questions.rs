//! What atmosd is asked while somebody types or drags. Of the answers to the same question only the last one counts.

use atmos_metrics::view::{Call, Checked, Dialog, Moved, Options, Place, Scale};
use atmos_metrics::wire::Value;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use super::Feed;
use super::requests::UNSENT;
use crate::link;

#[derive(Default)]
pub(super) struct Questions {
    /// How many were asked.
    count: u32,
    dialog: Question<Checked>,
    options: Question<Options>,
    moving: Question<Moved>,
}

/// One that is asked again and again.
struct Question<T> {
    /// What the last one was asked with.
    id: u32,
    waits: bool,
    /// The last answer, also while another is waited for.
    answer: Option<Result<T, String>>,
}

impl<T> Default for Question<T> {
    fn default() -> Question<T> {
        Question { id: 0, waits: false, answer: None }
    }
}

impl<T: DeserializeOwned> Question<T> {
    /// Takes in this answer if it is the one that is waited for.
    fn hear(&mut self, id: u32, answer: &Result<Value, String>) -> bool {
        let is_it = self.waits && self.id == id;
        if is_it {
            self.waits = false;
            let read = |all: &Value| all.deserialized().map_err(|e| e.to_string());
            self.answer = Some(answer.as_ref().map_err(String::clone).and_then(read));
        }
        is_it
    }

    fn asked(&mut self, id: u32, sent: bool) {
        (self.id, self.waits) = (id, sent);
        if !sent {
            self.answer = Some(Err(UNSENT.into()));
        }
    }

    fn last(&self) -> Option<&T> {
        self.answer.as_ref()?.as_ref().ok()
    }
}

impl Feed {
    /// Asks a question, and says with which id and whether it went off.
    fn question(&mut self, mut body: Json) -> (u32, bool) {
        self.questions.count += 1;
        let id = link::QUESTIONS + self.questions.count % (link::JOBS - link::QUESTIONS);
        body["id"] = json!(id);
        (id, self.send(&body))
    }

    /// Takes in the answer to one. True if it was still waited for.
    pub(super) fn told(&mut self, id: u32, answer: &Result<Value, String>) -> bool {
        let all = &mut self.questions;
        all.dialog.hear(id, answer)
            || all.options.hear(id, answer)
            || all.moving.hear(id, answer)
    }

    /// Nobody answers any more what was asked.
    pub(super) fn untold(&mut self) {
        let all = &mut self.questions;
        (all.dialog.waits, all.options.waits, all.moving.waits) = (false, false, false);
    }

    /// Asks what there is to say of what is typed in a dialog, by the names of its fields. For the value of a slider
    /// it goes `into` an argument, and has a scale.
    pub fn check(&mut self, dialog: &Dialog, does: &Call, slider: Option<(&str, &Scale)>, typed: &Json) {
        let mut value = json!({"dialog": dialog, "does": does, "typed": typed});
        if let Some((into, scale)) = slider {
            (value["into"], value["scale"]) = (json!(into), json!(scale));
        }
        let (id, sent) = self.question(json!({"op": "dialog.check", "value": value}));
        self.questions.dialog.asked(id, sent);
    }

    /// What there is to say of the open dialog, or why that isn't known. None while it is asked about.
    pub fn checked(&self) -> Option<Result<&Checked, &str>> {
        let question = &self.questions.dialog;
        question.answer.as_ref().filter(|_| !question.waits).map(|answer| answer.as_ref().map_err(String::as_str))
    }

    /// The same as it was before the last letter while that is asked about.
    pub fn last_checked(&self) -> Option<&Checked> {
        self.questions.dialog.last()
    }

    /// Forgets the dialog that was open.
    pub fn uncheck(&mut self) {
        self.questions.dialog = Question::default();
    }

    /// Searches the options of a menu of the open page: that of an item, or the one that a row of a list has under
    /// this label.
    pub fn search_options(&mut self, of: &Place, label: &str, query: &str) {
        let how = json!({"query": query, "entry": of.entry, "pick": label});
        let (id, sent) = self.question(json!({"op": "search.options", "key": of.key, "value": how}));
        self.questions.options.asked(id, sent);
    }

    /// What the last search of a menu has found.
    pub fn found_options(&self) -> Option<&Options> {
        self.questions.options.last()
    }

    /// Whether the last letter is still to be looked for.
    pub fn is_searching_options(&self) -> bool {
        self.questions.options.waits
    }

    /// Forgets the menu that was searched.
    pub fn leave_options(&mut self) {
        self.questions.options = Question::default();
    }

    /// Asks where the displays would be if one was moved.
    pub fn move_display(&mut self, name: &str, how: &Json) {
        let (id, sent) = self.question(json!({"op": "displays.move", "key": name, "value": how}));
        self.questions.moving.asked(id, sent);
    }

    /// Where they would be, as of the last answer.
    pub fn moved(&self) -> Option<&Moved> {
        self.questions.moving.last()
    }

    /// Whether the last move is still to be answered.
    pub fn is_moving(&self) -> bool {
        self.questions.moving.waits
    }

    pub fn forget_moved(&mut self) {
        self.questions.moving = Question::default();
    }
}

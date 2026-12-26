//! What can be done with an entry: its slider, its pickers, and its buttons.

use std::rc::Rc;

use crate::metrics::{AtmosChangesRow, Call, Metric, Offered, Turn};
use crate::state::{Asks, Field, Lever};

/// A slider in the card of an entry.
#[derive(Clone, Debug)]
pub struct Slide {
    /// Empty where there is nothing else to an entry: then it stands beside its name, in a single row.
    pub label: &'static str,
    pub lever: Lever,
    /// None while it isn't known, or if it can't be.
    pub value: Option<f64>,
    /// Said when it can't be.
    pub none: &'static str,
    /// Whether what it sets is muted, and what changes that.
    pub mute: Option<(bool, Call)>,
}

/// A picker whose options run an action.
#[derive(Clone)]
pub struct Pick {
    /// Empty where the entry is called what it chooses.
    pub label: &'static str,
    pub now: String,
    pub options: Vec<Offered>,
    pub choose: Rc<dyn Fn(&str) -> Call>,
}

#[derive(Clone)]
pub struct Button {
    pub label: String,
    pub does: Does,
    /// Asked first.
    pub confirm: Option<String>,
    /// What its dialog is called, when it isn't the label and what the button belongs to.
    pub title: Option<String>,
    /// What the name of its row is the name of, for its dialog to say: "Remove Firefox?" would be about the browser, and
    /// not "the shortcut for" it.
    pub of: &'static str,
    /// What it needs to know.
    pub fields: Vec<Field>,
    /// What it does, for the dialog that asks for those.
    pub tells: String,
    /// A file to choose first.
    pub asks: Option<Asks>,
    /// It takes something away.
    pub danger: bool,
}

#[derive(Clone)]
pub enum Does {
    Run(Call),
    /// Undoes a change, or makes it again.
    Turn(Turn, Box<AtmosChangesRow>),
    /// Asks for a new text.
    Edit(Metric),
    /// Copies this, to use it elsewhere.
    Copy(&'static str),
}

impl Button {
    pub(crate) fn run(label: &str, call: Call) -> Button {
        Button::does(label, Does::Run(call))
    }

    pub(crate) fn turn(turn: Turn, change: AtmosChangesRow) -> Button {
        let label = if turn == Turn::Redo { "Redo" } else { "Undo" };
        Button::does(label, Does::Turn(turn, Box::new(change)))
    }

    pub(crate) fn does(label: &str, does: Does) -> Button {
        Button {
            label: label.into(),
            does,
            confirm: None,
            title: None,
            of: "",
            fields: Vec::new(),
            tells: String::new(),
            asks: None,
            danger: false,
        }
    }

    pub(crate) fn confirm(mut self, question: impl Into<String>) -> Button {
        self.confirm = Some(question.into());
        self.danger = true;
        self
    }

    pub(crate) fn of(mut self, kind: &'static str) -> Button {
        self.of = kind;
        self
    }

    pub(crate) fn field(mut self, field: Field) -> Button {
        self.fields.push(field);
        self
    }

    pub(crate) fn tells(mut self, what: &str) -> Button {
        self.tells = what.into();
        self
    }

    /// Where its progress is found in [`crate::metrics::Feed::work`].
    pub fn key(&self) -> String {
        match &self.does {
            Does::Run(call) => call.key(),
            Does::Turn(turn, change) => turn.key(&change.id),
            Does::Edit(metric) => metric.name().into(),
            Does::Copy(what) => format!("copy {what}"),
        }
    }
}

//! The buttons of a page that run an action.

use super::section::Item;
use super::{Button, Does};
use crate::metrics::{Action, Call, Metric, Reading, State, Value};
use crate::state::{Asks, Field};

/// What a reading has to say for a button to be there.
#[derive(Clone, Copy)]
pub enum While {
    Always,
    Is(bool),
    /// There is none of it, or it is off: see [`Metric::without`].
    Without,
    /// There is some.
    With,
}

impl While {
    /// Without a value there is no telling, so what might help is there. What the machine doesn't
    /// have can't be changed.
    pub(super) fn holds(self, metric: Metric, now: &Reading) -> bool {
        match (self, now.values.get("")) {
            (While::Always, _) => true,
            (_, None) => matches!(now.state, State::Failed | State::Denied),
            (While::Is(on), Some(value)) => *value == Value::Flag(on),
            (While::Without, Some(value)) => metric.is_without(value),
            (While::With, Some(value)) => !metric.is_without(value),
        }
    }
}

/// The buttons of an [`Item::With`] that are there with this reading of its metric.
pub fn offered(metric: Metric, runs: &'static [(While, Run)], now: &Reading) -> impl Iterator<Item = &'static Run> {
    runs.iter().filter(move |(when, _)| when.holds(metric, now)).map(|(_, run)| run)
}

/// A button for an action.
pub struct Run {
    pub action: Action,
    pub args: &'static [(&'static str, Arg)],
    pub label: &'static str,
    pub hint: &'static str,
    pub button: &'static str,
    /// Asked first. Empty when it just happens.
    pub confirm: &'static str,
    pub fields: &'static [Field],
    pub asks: Option<Asks>,
    pub count: Option<Count>,
    pub each: Option<Each>,
}

/// What has to be chosen in a menu, which is there in place of the button and called as that is: the argument it
/// is for, what there is, and what to call it.
pub type Each = (&'static str, &'static [&'static str], fn(&str) -> String);

/// The table of what a button is for, and what to say of that many rows.
pub type Count = (Metric, fn(usize) -> String);

#[derive(Clone, Copy)]
pub enum Arg {
    Text(&'static str),
    Flag(bool),
}

pub(super) const fn run(action: Action, label: &'static str, hint: &'static str, button: &'static str) -> Run {
    Run { action, args: &[], label, hint, button, confirm: "", fields: &[], asks: None, count: None, each: None }
}

impl Run {
    pub(super) const fn args(mut self, args: &'static [(&'static str, Arg)]) -> Run {
        self.args = args;
        self
    }

    pub(super) const fn confirm(mut self, question: &'static str) -> Run {
        self.confirm = question;
        self
    }

    pub(super) const fn fields(mut self, fields: &'static [Field]) -> Run {
        self.fields = fields;
        self
    }

    pub(super) const fn count(mut self, table: Metric, says: fn(usize) -> String) -> Run {
        self.count = Some((table, says));
        self
    }

    pub(super) const fn each(mut self, each: Each) -> Run {
        self.each = Some(each);
        self
    }

    pub(super) const fn file(mut self, asks: Asks) -> Run {
        self.asks = Some(asks);
        self
    }

    pub(super) const fn item(self) -> Item {
        Item::Run(self)
    }

    pub fn call(&self) -> Call {
        self.args.iter().fold(Call::new(self.action), |call, (name, arg)| match arg {
            Arg::Text(text) => call.with(name, *text),
            Arg::Flag(on) => call.with(name, *on),
        })
    }

    pub fn button(&self) -> Button {
        Button {
            label: self.button.into(),
            does: Does::Run(self.call()),
            confirm: (!self.confirm.is_empty()).then(|| self.confirm.into()),
            // Its row already says what it does, as in "Remove the fingerprint".
            title: Some(match self.action {
                // From whatever page, and not a service or a program.
                Action::PowerRestart => "Restart the machine?".into(),
                Action::PowerShutDown => "Shut down the machine?".into(),
                _ if self.confirm.is_empty() => self.label.into(),
                _ => format!("{}?", self.label),
            }),
            of: "",
            fields: self.fields.to_vec(),
            // What follows is about its row.
            tells: self.hint.split_inclusive(". ").next().unwrap_or_default().trim_end().into(),
            asks: self.asks,
            // As in a list, what has to be confirmed takes something away.
            danger: !self.confirm.is_empty(),
        }
    }
}

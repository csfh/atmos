//! Changes: asking for them, keeping them, and undoing them. atmosd makes them, and remembers how it was.

mod displays;
mod dock;

pub use displays::Arranged;

use super::AppState;
use super::visits::Added;
use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, Turn};
use crate::pages;

impl AppState {
    /// Asks for an action. What it does that the open page doesn't show is told once it is done.
    pub fn run(&mut self, call: &Call) {
        self.metrics.run(call);
        let given = |which: &str| call.args.iter().find(|(name, _)| *name == which).and_then(|(_, v)| v.as_str());
        let told = match call.action {
            Action::DockPin => given("id").map(|id| (Hub::Bar, format!("{} was added to the dock", self.app_name(id)))),
            Action::DockUnpin => {
                given("id").map(|id| (Hub::Bar, format!("{} was removed from the dock", self.app_name(id))))
            }
            Action::KeysAddShortcut => given("name").zip(given("keys")).map(|(name, typed)| {
                let keys = pages::combination(typed).unwrap_or_else(|| typed.into());
                (Hub::Keybindings, format!("{keys} was added as a shortcut for {name}"))
            }),
            _ => None,
        };
        if let Some((hub, said)) = told.filter(|(hub, _)| *hub != self.active_hub) {
            self.toasts.telling.insert(call.key(), (hub, said));
        }
        match call.action {
            // Its row goes, and with it the place that would say so.
            Action::DisksEject => _ = self.toasts.left.insert(call.key(), self.active_hub),
            // It gets a file of the same name in the folder of its event.
            Action::HooksAdd => {
                let (event, file) = (given("event").unwrap_or_default(), given("file").unwrap_or_default());
                let name = file.rsplit('/').next().unwrap_or(file);
                self.arrival.added = Some(Added {
                    list: format!("list {}", Metric::HooksScripts.name()),
                    name: pages::hook_title(name),
                    key: Some(format!("{event}.d/{name}")),
                    had: None,
                    by: call.key(),
                    new: true,
                    until: None,
                });
            }
            _ => {}
        }
    }

    /// Keeps the change on trial that ends first, or undoes it. False if there is none that can be seen. A key
    /// that is still held doesn't answer the next one as well.
    pub fn answer_trial(&mut self, keep: bool, held: bool) -> bool {
        let trials = self.metrics.trials();
        let Some(first) = trials.first().filter(|_| self.overlay.is_none()) else { return false };
        if !held && self.metrics.can_turn(first) {
            self.metrics.turn(if keep { Turn::Keep } else { Turn::Undo }, first);
        }
        true
    }

    /// Undoes the last change, and what was before it the next time, or makes it again. False if there is nothing. A
    /// key that is still held goes only one step.
    pub fn take_back(&mut self, turn: Turn, held: bool) -> bool {
        // A text has its own way back.
        let typing = self.search.field.focused || self.form.fields.values().any(|edit| edit.focused);
        !typing && !held && self.go_over(turn)
    }

    /// What [`AppState::go_over`] would undo, or make again. None while something is on trial, which has a way
    /// back of its own.
    pub fn next_over(&self, turn: Turn) -> Option<String> {
        if !self.metrics.trials().is_empty() {
            return None;
        }
        self.metrics.next(turn).map(|change| pages::told(self, (&change).into()).name())
    }

    /// [`AppState::take_back`], wherever the keyboard is.
    pub fn go_over(&mut self, turn: Turn) -> bool {
        // Without atmosd it would only fail.
        if self.overlay.is_some() || self.alone() {
            return false;
        }
        self.settle_nudge();
        // What is under way will be the last one.
        if self.metrics.next(turn).is_none() && self.metrics.busy().next().is_none() {
            return false;
        }
        self.metrics.turn_last(turn);
        true
    }

    /// Takes away the tip of a button of these that has nothing left to do, or it would come back with the next
    /// change by itself.
    pub fn drop_spent_tip(&mut self) {
        let turn = match self.tips.on.as_deref() {
            Some("take-back") => Turn::Undo,
            Some("make-again") => Turn::Redo,
            _ => return,
        };
        if self.next_over(turn).is_none() {
            self.tips.on = None;
        }
    }

    /// Lets the controls say how their last changes went. Says whether any now says something else.
    pub fn know(&mut self) -> bool {
        let known = self.metrics.over().map(|(key, work)| (key.clone(), work.clone())).collect();
        self.focus.known_at = None;
        std::mem::replace(&mut self.focus.known, known) != self.focus.known
    }
}

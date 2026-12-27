//! What pressing a button does, and asking for a change.

use atmos_metrics::view::{Button, Call, Stage, Switch, Trial};
use rune::Tx;

use super::AppState;
use crate::feed::Turn;

/// Something under way that says what to do meanwhile, one after the other.
pub struct Staged {
    /// The key of its progress.
    pub key: String,
    pub stages: Vec<Stage>,
    /// When it began, on Rune's clock. The next frame sets that.
    pub begun: Option<f64>,
    /// How many of them have begun.
    pub at: usize,
}

impl AppState {
    /// Does what a button is for, which may have to be asked about first, or need a file. `own` is the button's key.
    pub fn press(&mut self, button: &Button, own: &str, tx: &mut Tx) {
        if !button.copies.is_empty() {
            return self.copy(&button.copies, own, tx);
        }
        self.press_for(button);
    }

    /// The same for one that copies nothing.
    pub fn press_for(&mut self, button: &Button) {
        let Some(does) = &button.does else { return };
        match (&button.asks, &button.file) {
            (_, Some(file)) => self.with_file(file, does),
            (Some(asks), None) => self.ask(asks, does),
            (None, None) => self.run(does),
        }
        if !button.meanwhile.is_empty() {
            let stages = button.meanwhile.clone();
            self.staged = Some(Staged { key: does.key.clone(), stages, begun: None, at: 0 });
        }
    }

    /// Copies a text, and has the button with this key say so for a moment.
    pub fn copy(&mut self, text: &str, own: &str, tx: &mut Tx) {
        tx.copy(text);
        self.copied = Some((own.into(), None));
    }

    /// Flips a switch, which may have to be asked about first.
    pub fn flip(&mut self, switch: &Switch) {
        let (on, turns) = self.feed.flipped(switch);
        let turns = turns.clone();
        match switch.asks.as_ref().filter(|_| on == switch.on) {
            Some(asks) => self.ask(asks, &turns),
            None => self.run(&turns),
        }
    }

    /// Asks atmosd for a change.
    pub fn run(&mut self, call: &Call) {
        self.hold_themes(call);
        self.feed.run(call);
    }

    /// What is to be done while this is under way, if it says so.
    pub fn stage(&self, key: &str) -> Option<&str> {
        let staged = self.staged.as_ref().filter(|staged| staged.key == key)?;
        staged.stages.get(staged.at).map(|stage| stage.says.as_str())
    }

    /// Keeps the change on trial that ends first, or undoes it. False if there is none that can be seen.
    pub fn answer_trial(&mut self, keep: bool) -> bool {
        let Some(first) = self.feed.frame().trials.first().filter(|_| self.overlay.is_none()).cloned() else {
            return false;
        };
        self.answer(&first, keep);
        true
    }

    /// Keeps a change that is on trial, or undoes it.
    pub fn answer(&mut self, trial: &Trial, keep: bool) {
        if self.feed.can_turn(trial) {
            let call = if keep { &trial.keep } else { &trial.undo };
            self.run(call);
        }
    }

    /// Undoes the last change, and what was before it the next time, or makes it again. False if there is nothing.
    pub fn take_back(&mut self, turn: Turn) -> bool {
        // A text has its own way back.
        !self.typing() && self.go_over(turn)
    }

    /// What [`AppState::go_over`] would undo, or make again. None while something is on trial, which has a way
    /// back of its own.
    pub fn next_over(&self, turn: Turn) -> Option<&str> {
        let next = Some(self.feed.next(turn)).filter(|next| !next.is_empty());
        next.filter(|_| self.feed.frame().trials.is_empty())
    }

    /// [`AppState::take_back`], wherever the keyboard is.
    pub fn go_over(&mut self, turn: Turn) -> bool {
        // Without atmosd it would only fail.
        if self.overlay.is_some() || self.alone() {
            return false;
        }
        self.settle_nudge();
        // What is under way will be the last one.
        if self.feed.next(turn).is_empty() && self.feed.busy().next().is_none() {
            return false;
        }
        self.run(&turn.call());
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
}

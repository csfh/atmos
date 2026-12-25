//! Taking changes back, and making them again.

use crate::metrics::{AtmosTrialsRow, End, To, Value, Work};
use crate::pages;
use crate::state::AppState;

impl AppState {
    /// Keeps the change on trial that ends first, or takes it back. False if there is none that can
    /// be seen. A key that is still held doesn't answer the next one as well.
    pub fn answer_trial(&mut self, keep: bool, held: bool) -> bool {
        let trials = self.metrics.table::<AtmosTrialsRow>();
        let Some(first) = trials.first().filter(|_| self.overlay.is_none()) else { return false };
        let work = self.metrics.work(&format!("trial {}", first.name));
        let settled = matches!(work, Some(Work::Busy | Work::Done(_) | Work::Partly(_)));
        if !held && !settled {
            self.metrics.settle_trial(&first.name, keep);
        }
        true
    }

    /// Takes back what was changed last in this window, and what was before it the next time. Going
    /// `forth` makes it again. False if there is nothing. A key that is still held goes only one step.
    pub fn take_back(&mut self, forth: bool, held: bool) -> bool {
        // A text has its own way back.
        let typing = self.search.focused || self.fields.values().any(|edit| edit.focused);
        !typing && !held && self.go_over(forth)
    }

    /// What [`AppState::go_over`] would take back, or make again. None while something is on trial, which
    /// has a way back of its own.
    pub fn next_over(&self, forth: bool) -> Option<String> {
        if !self.metrics.table::<AtmosTrialsRow>().is_empty() {
            return None;
        }
        let end = self.metrics.next(forth)?;
        Some(match &end.to {
            To::Set(metric, _) => {
                let hub = pages::home_of(*metric).map_or(self.active_hub, |found| found.hub);
                pages::place_of(hub, metric.name()).map_or(hub.label(), |(label, _)| label).into()
            }
            To::Level(..) => format!("Brightness of {}", end.name.as_deref().unwrap_or("the display")),
            To::Row(.., of) => pages::capital(of),
        })
    }

    /// [`AppState::take_back`], wherever the keyboard is.
    pub fn go_over(&mut self, forth: bool) -> bool {
        // Without atmosd it would only fail, and not be there to be made again.
        if self.overlay.is_some() || self.alone() {
            return false;
        }
        self.settle_nudge();
        let Some((End { to, name }, until)) = self.metrics.go(forth) else { return false };
        let (key, hub, said) = match &to {
            To::Set(metric, value) => {
                let hub = pages::home_of(*metric).map_or(self.active_hub, |found| found.hub);
                let value = name.unwrap_or_else(|| pages::named(self, *metric, value));
                let said = if forth { format!("Changed to {value} again") } else { format!("Back to {value}") };
                (metric.name().to_string(), hub, said)
            }
            To::Level(lever, value) => {
                let (of, value) = (name.unwrap_or_default(), pages::write(lever.metric, &Value::Number(*value)));
                let is = if forth { format!("{value} again") } else { format!("back to {value}") };
                let (hub, what) = lever.called(&of);
                (lever.call(0.0).key(), hub, format!("{what} is {is}"))
            }
            To::Row(call, hub, _) => (call.key(), *hub, name.unwrap_or_default()),
        };
        match to {
            To::Set(metric, value) => self.metrics.put_back(metric, value),
            To::Level(lever, value) => {
                self.metrics.run(&lever.call(value));
                let (table, column) = lever.told_in();
                self.metrics.suppose(table, &lever.item, column, value);
            }
            To::Row(call, ..) => {
                // What was said of the way there may be under another key, and isn't so any more.
                if let To::Row(other, ..) = until.to {
                    let other = other.key();
                    self.toasts.retain(|toast| toast.key != other);
                    self.metrics.forget(&other);
                }
                self.metrics.change(&call);
            }
        }
        self.taken.insert(key, (hub, said));
        // Its button has nothing left to say, and can't tell when the pointer leaves it.
        if self.next_over(forth).is_none() {
            self.tip = None;
        }
        true
    }
}

//! The latest reading of each metric that is watched.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::json;

use super::Feed;
use super::requests::Work;
#[cfg(test)]
use crate::metrics::link;
use crate::metrics::{Action, Metric, Row};
use atmos_metrics::{Reading, State, Value};

impl Feed {
    /// Lets a reading arrive as if atmosd had sent it.
    #[cfg(test)]
    pub fn arrives(&mut self, metric: Metric, reading: Reading) {
        self.link = Some(link::Link::told(vec![link::News::Reading(metric, reading)]));
    }

    /// Puts a value that was asked for into a table, until that is read again: into this column of the row whose
    /// column `of` says `item`.
    pub fn suppose(&mut self, (table, of, column): (Metric, &str, &str), item: &str, value: f64) {
        let Some(reading) = self.readings.get_mut(&table) else { return };
        for row in Rc::make_mut(reading).rows.iter_mut().filter(|row| row[of] == *item) {
            row[column] = if row[column].is_string() { json!(value.to_string()) } else { json!(value) };
        }
    }

    /// Whether what arrived last had been waited for, with placeholders where it is now.
    pub fn awaited(&self) -> bool {
        self.awaited
    }

    /// Shows a value that a setting is about to have, which isn't asked for yet.
    pub fn foresee(&mut self, metric: Metric, value: Value) {
        self.ahead = Some((metric, value));
    }

    /// What was foreseen last, to ask for it now.
    pub fn take_foreseen(&mut self) -> Option<(Metric, Value)> {
        self.ahead.take()
    }

    /// The value to show: the one that is about to be set, or being set, or the one last read.
    pub fn value(&self, metric: Metric) -> Option<&Value> {
        let ahead = self.ahead.as_ref().filter(|(of, _)| *of == metric).map(|(_, value)| value);
        ahead.or_else(|| self.wanted(metric)).or_else(|| self.get(metric).value())
    }

    pub fn flag(&self, metric: Metric) -> Option<bool> {
        match self.value(metric) {
            Some(Value::Flag(on)) => Some(*on),
            _ => None,
        }
    }

    pub fn number(&self, metric: Metric) -> Option<f64> {
        match self.value(metric) {
            Some(Value::Number(v)) => Some(*v),
            _ => None,
        }
    }

    /// How many threads the processor has: 32 of "16 cores, 32 threads".
    pub fn threads(&self) -> Option<u32> {
        let all = self.text(Metric::HardwareThreads)?;
        all.rsplit(", ").next()?.split(' ').next()?.parse().ok().filter(|n| *n > 0)
    }

    pub fn text(&self, metric: Metric) -> Option<&str> {
        match self.value(metric) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// Tells why this machine didn't have some of the metrics the last time. It is taken to be so still, until
    /// they are read: their pages would make room for them, only to close it again.
    pub fn expect(&mut self, missing: impl IntoIterator<Item = (Metric, String)>) {
        for (metric, reason) in missing {
            let reading = Reading { state: State::Unavailable, reason: Some(reason), ..Reading::default() };
            self.kept.insert(metric, reading.into());
        }
    }

    /// Watches exactly these. A metric that wasn't watched starts as it was read last, or else as pending.
    pub fn watch(&mut self, metrics: &[Metric]) {
        if self.readings.len() == metrics.len() && metrics.iter().all(|m| self.readings.contains_key(m)) {
            return;
        }
        for (metric, reading) in std::mem::take(&mut self.readings) {
            if metrics.contains(&metric) {
                self.readings.insert(metric, reading);
            } else if reading.state != State::Pending {
                self.kept.insert(metric, reading);
            }
        }
        self.dated.retain(|m| self.readings.contains_key(m));
        for &metric in metrics {
            self.readings.entry(metric).or_insert_with(|| {
                let kept = self.kept.remove(&metric);
                if kept.is_some() {
                    self.dated.insert(metric);
                    self.given = true;
                }
                kept.unwrap_or_default()
            });
        }
        if let Some(link) = &self.link {
            link.want(metrics);
        }
    }

    /// Takes in a reading, and says whether it is another. One can still arrive just after its hub closed.
    pub(super) fn take_in(&mut self, metric: Metric, reading: Reading) -> bool {
        let Some(shown) = self.readings.get_mut(&metric) else { return false };
        if reading.state == State::Pending {
            // atmosd is still reading it, as after it was started again. What was there says more than that.
            return shown.state != State::Pending && self.dated.insert(metric);
        }
        let changed = !shown.same(&reading);
        self.awaited |= self.dated.remove(&metric) || shown.state == State::Pending;
        *shown = reading.into();
        changed
    }

    /// Whether what is read of this now has to wait. A page that was opened meanwhile shows what there is.
    pub(super) fn holds(&self, metric: Metric) -> bool {
        self.restarts_audio() && metric.name().starts_with("audio.") && self.get(metric).state != State::Pending
    }

    /// Whether sound is on its way back. Until it is there are no speakers and no microphone for a moment.
    pub(super) fn restarts_audio(&self) -> bool {
        self.work(Action::AudioRestart.name()) == Some(&Work::Busy)
    }

    /// Whether a metric is being watched.
    pub fn followed(&self, metric: Metric) -> bool {
        self.readings.contains_key(&metric)
    }

    /// Whether what there is of a metric was kept from before, and it isn't read again yet.
    pub fn is_dated(&self, metric: Metric) -> bool {
        self.dated.contains(&metric)
    }

    /// Whether a reading of a metric is on its way: there is none yet, or only what was kept.
    pub fn awaits(&self, metric: Metric) -> bool {
        self.get(metric).state == State::Pending || self.is_dated(metric) && self.lost.is_none()
    }

    /// The latest reading, pending when the metric isn't watched.
    pub fn get(&self, metric: Metric) -> &Reading {
        static PENDING: Reading = Reading {
            state: State::Pending,
            reason: None,
            at: 0,
            values: BTreeMap::new(),
            rows: Vec::new(),
            options: Vec::new(),
        };
        self.readings.get(&metric).map_or(&PENDING, Rc::as_ref)
    }

    /// The latest reading of a watched metric, to hold on to. Another one is in its place as soon as
    /// it says something else.
    pub fn held(&self, metric: Metric) -> Option<&Rc<Reading>> {
        self.readings.get(&metric)
    }

    /// The rows of a table, in atmosd's order. Whether they are current is in [`Feed::get`].
    pub fn table<R: Row>(&self) -> Vec<R> {
        self.get(R::METRIC).rows.iter().filter_map(|row| R::deserialize(row).ok()).collect()
    }

    /// Puts a reading in place, for tests.
    pub fn put(&mut self, metric: Metric, reading: Reading) {
        self.readings.insert(metric, reading.into());
        self.dated.remove(&metric);
        self.given = true;
    }
}

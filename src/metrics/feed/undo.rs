//! Taking back what was changed in this window, and making it again.

use std::time::{Duration, Instant};

use super::Feed;
use super::requests::Work;
use crate::hub::Hub;
use crate::metrics::link;
use crate::metrics::{Kind, Metric};
use crate::state::Lever;
use atmos_metrics::Call;
use atmos_metrics::Offered;
use atmos_metrics::Value;

/// What a setting is to be.
#[derive(Clone, PartialEq, Debug)]
pub enum To {
    Set(Metric, Value),
    Level(Lever, f64),
    /// The switch or picker of a row, on this page, and what the row is called.
    Row(Call, Hub, String),
}

/// One end of a change: how it was before, or how it is since.
#[derive(Clone, PartialEq, Debug)]
pub struct End {
    pub to: To,
    /// What the value is called, or the display it is of, if that has a name. Another page doesn't
    /// know it. Of a row, it is all there is to say once it is so again.
    pub name: Option<String>,
}

/// A change that can be taken back, or made again.
pub(super) struct Made {
    /// The last request about it.
    pub(super) id: u32,
    pub(super) key: String,
    was: End,
    now: End,
    pub(super) at: Instant,
    /// Whether that request makes it again.
    again: bool,
}

impl Feed {
    pub(super) fn end(&self, metric: Metric, value: Value) -> End {
        let named = |o: &&Offered| matches!(&value, Value::Text(text) if *text == o.value);
        let name = self.get(metric).options.iter().find(named).map(|option| option.label.clone());
        End { to: To::Set(metric, value), name }
    }

    /// Notes how to take back what was just asked for under this key.
    pub fn note(&mut self, key: &str, was: End, now: End) {
        /// The steps of a slider that follow each other this fast are one change.
        const PAUSE: Duration = Duration::from_secs(2);
        /// Nobody goes back further one by one.
        const MOST: usize = 50;
        if self.work(key) != Some(&Work::Busy) {
            return;
        }
        // From here it goes another way than before.
        self.unmade.clear();
        let (id, at) = (link::JOBS + self.last_job, Instant::now());
        let slides = match &was.to {
            To::Set(metric, _) => metric.kind() == Kind::Level,
            To::Level(..) => true,
            To::Row(..) => false,
        };
        if let Some(last) = self.made.last_mut().filter(|last| slides && last.key == key && last.at.elapsed() < PAUSE) {
            (last.id, last.at, last.now, last.again) = (id, at, now, false);
            return;
        }
        if self.made.len() == MOST {
            self.made.remove(0);
        }
        self.made.push(Made { id, key: key.into(), was, now, at, again: false });
    }

    /// The latest change that can be taken back.
    pub fn last_made(&self) -> Option<u32> {
        self.made.last().map(|made| made.id)
    }

    /// Forgets the changes that only this would take back, as it is done in another way.
    pub fn forget_undo(&mut self, back: &Call) {
        self.made.retain(|made| !matches!(&made.was.to, To::Row(call, ..) if call == back));
    }

    /// Makes the latest change one with the one before it, if that is `first`.
    pub fn join(&mut self, first: Option<u32>) {
        if let [.., before, last] = &mut self.made[..]
            && Some(before.id) == first
            && before.key == last.key
        {
            last.was = before.was.clone();
            self.made.remove(self.made.len() - 2);
        }
    }

    /// What [`Feed::go`] would ask for.
    pub fn next(&self, forth: bool) -> Option<&End> {
        let all = if forth { &self.unmade } else { &self.made };
        all.iter().rev().map(|made| if forth { &made.now } else { &made.was }).find(|end| !self.is_so(end))
    }

    /// What says how the settings are now that would be taken back or made again next.
    pub fn turning(&self) -> impl Iterator<Item = Metric> {
        // Not the next that makes a difference: that is known only of what is followed.
        let ends = [self.made.last().map(|made| &made.now), self.unmade.last().map(|made| &made.was)];
        ends.into_iter().flatten().filter_map(|end| match &end.to {
            To::Set(metric, _) => Some(*metric),
            To::Level(lever, _) => Some(lever.told_in().0),
            To::Row(..) => None,
        })
    }

    /// Whether going there would change nothing.
    fn is_so(&self, end: &End) -> bool {
        matches!(&end.to, To::Set(metric, value) if self.value(*metric).is_some_and(|now| metric.alike(now, value)))
    }

    /// How it is now, where that isn't what a change made of it: a shortcut or another program was there since.
    /// None too where nobody knows, as on another page.
    fn since(&self, end: &End) -> Option<End> {
        match &end.to {
            To::Set(metric, value) => {
                let now = self.value(*metric).filter(|now| !metric.alike(now, value))?;
                Some(self.end(*metric, now.clone()))
            }
            To::Level(lever, value) => {
                let now = lever.found_in(&self.get(lever.told_in().0).rows)?;
                // A device may round what it is given. Of its own controls it says how fine they are.
                let near = lever.own.as_ref().map_or(0.5, |own| own.range.2 / 2.0);
                let now = Some(now).filter(|now| (now - value).abs() >= near)?;
                Some(End { to: To::Level(lever.clone(), now), name: end.name.clone() })
            }
            To::Row(..) => None,
        }
    }

    /// Goes back over the latest change that still makes a difference, or forth over the one that
    /// was taken back last. Says what to ask for, which has to be the next request, and how it was
    /// until then. That is where the opposite leads, also if it isn't what the change had made of it.
    pub fn go(&mut self, forth: bool) -> Option<(End, End)> {
        loop {
            let mut made = if forth { self.unmade.pop() } else { self.made.pop() }?;
            let (mut end, mut until) = (made.was.clone(), made.now.clone());
            if forth {
                std::mem::swap(&mut end, &mut until);
            }
            if self.is_so(&end) {
                continue;
            }
            // What a display was just asked for may be there already, though it failed.
            if let Some(now) = self.since(&until).filter(|now| now.to != end.to) {
                *if forth { &mut made.was } else { &mut made.now } = now.clone();
                until = now;
            }
            (made.id, made.again) = (link::JOBS + self.last_job + 1, forth);
            if forth { &mut self.made } else { &mut self.unmade }.push(made);
            return Some((end, until));
        }
    }

    /// Puts a change where it was before the request that has failed. What wasn't made at all is
    /// forgotten.
    pub(super) fn missed(&mut self, id: u32) {
        if let Some(i) = self.unmade.iter().position(|made| made.id == id) {
            let made = self.unmade.remove(i);
            self.made.push(made);
        } else if let Some(i) = self.made.iter().position(|made| made.id == id) {
            let made = self.made.remove(i);
            if made.again {
                self.unmade.push(made);
            }
        }
    }
}

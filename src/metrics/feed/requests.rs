//! What atmosd was asked to do, and how that is going.

use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use super::Feed;
use super::turning::Turn;
use crate::metrics::link::{self, Done, Missed, Refusal};
use crate::metrics::{Action, Metric};
use atmos_metrics::{Call, State, Value};

/// Why something wasn't even asked for. It is as true once atmosd is back.
pub(super) const UNSENT: &str = "the Atmos service was not connected";

/// How long after a change the rows that it is about are read again at most.
const READ_AGAIN: Duration = Duration::from_secs(2);

/// How a change or an action is going.
#[derive(Clone, PartialEq, Debug)]
pub enum Work {
    Busy,
    /// What atmosd had to say, which may be nothing.
    Done(String),
    /// Some of it was done, of which atmosd says something, and some wasn't.
    Partly(String, Vec<Missed>),
    /// Nothing was done yet: these are the settings that it would change.
    Would(Vec<String>),
    /// Why, and which of the things that were given is wrong, if one is.
    Failed(String, Option<String>),
}

/// A request whose answer is still to come.
pub(super) struct Job {
    pub(super) key: String,
    /// The setting it changes, and to what.
    sets: Option<(Metric, Value)>,
    /// What it does with the last change, whichever that is.
    turns: Option<Turn>,
}

/// What was asked for with the switch or a picker of a row, until the row is read again.
pub(super) struct Asked {
    subject: String,
    pub(super) call: Call,
    /// When atmosd said that it is done.
    done: Option<Instant>,
}

impl Job {
    pub(super) fn called(key: &str) -> Job {
        Job { key: key.into(), sets: None, turns: None }
    }

    pub(super) fn turning(key: &str, turn: Turn) -> Job {
        Job { turns: Some(turn), ..Job::called(key) }
    }
}

impl Feed {
    /// Changes a setting. Until atmosd answers, [`Feed::wanted`] is the new value.
    pub fn set(&mut self, metric: Metric, value: Value) {
        self.tried.insert(metric, value.clone());
        let body = json!({"op": "metrics.set", "key": metric.name(), "value": value});
        self.start(Job { sets: Some((metric, value)), ..Job::called(metric.name()) }, body);
    }

    /// Runs an action.
    pub fn run(&mut self, call: &Call) {
        // How it went when something else was done to the same thing is no news any more.
        let key = call.key();
        let split = |key: &str| {
            let (action, thing) = key.split_once(' ')?;
            Some((action.split('.').next()?.to_string(), thing.to_string()))
        };
        let same = split(&key);
        self.work.retain(|had, work| *work == Work::Busy || same.is_none() || split(had) != same);
        if let Some(subject) = call.subject() {
            self.asked.retain(|asked| asked.subject != subject);
            self.asked.push(Asked { subject, call: call.clone(), done: None });
        }
        self.start(Job::called(&key), call.request());
    }

    /// What was asked for last with the control of a row that this is one choice of. It shows that at once, and
    /// until the row is read again, which is a moment after atmosd has done it.
    pub fn asked(&self, choice: &Call) -> Option<&Call> {
        let subject = choice.subject()?;
        self.asked.iter().find(|asked| asked.subject == subject && self.counts(asked)).map(|asked| &asked.call)
    }

    /// Whether a switch is on that was so when it was read, and what flips it: as it was asked for, and not only once
    /// that is done.
    pub fn flipped(&self, on: bool, flip: &Call) -> (bool, Call) {
        match self.asked(flip).map(Call::turns_on) {
            Some(now) if now != on => (now, flip.opposite()),
            _ => (on, flip.clone()),
        }
    }

    /// All that [`Feed::asked`] would answer, the last one at the end.
    pub fn all_asked(&self) -> impl Iterator<Item = &Call> {
        self.asked.iter().filter(|asked| self.counts(asked)).map(|asked| &asked.call)
    }

    fn counts(&self, asked: &Asked) -> bool {
        match self.work(&asked.call.key()) {
            Some(Work::Busy) => true,
            Some(Work::Done(_)) => asked.done.is_some_and(|at| at.elapsed() < READ_AGAIN),
            _ => false,
        }
    }

    /// Forgets what was asked for of rows that have been read again by now, and says in how long the next one is.
    pub fn settle_asked(&mut self) -> (bool, Option<Duration>) {
        let all = std::mem::take(&mut self.asked);
        let had = all.len();
        self.asked = all.into_iter().filter(|asked| self.counts(asked)).collect();
        let next = self.asked.iter().filter_map(|asked| Some(READ_AGAIN.saturating_sub(asked.done?.elapsed()))).min();
        (self.asked.len() != had, next)
    }

    /// Whether it went off. A feed without a link, which only tests have, keeps it.
    pub(super) fn send(&mut self, body: Json) -> bool {
        match &self.link {
            Some(link) => link.send(&body),
            None => {
                self.unsent.push(body);
                true
            }
        }
    }

    pub(super) fn start(&mut self, job: Job, mut body: Json) {
        self.last_job += 1;
        let id = link::JOBS + self.last_job;
        body["id"] = json!(id);
        if self.send(body) {
            self.work.insert(job.key.clone(), Work::Busy);
            self.jobs.insert(id, job);
        } else {
            // The banner over the page tells why.
            self.work.insert(job.key, Work::Failed(UNSENT.into(), None));
        }
    }

    /// How the change with this key is going: a metric's name, or [`Call::key`].
    pub fn work(&self, key: &str) -> Option<&Work> {
        self.work.get(key)
    }

    /// How everything went that is over, by key.
    pub fn over(&self) -> impl Iterator<Item = (&String, &Work)> {
        self.work.iter().filter(|(_, work)| **work != Work::Busy)
    }

    /// The keys of what is under way.
    pub fn busy(&self) -> impl Iterator<Item = &str> {
        self.work.iter().filter(|(_, work)| **work == Work::Busy).map(|(key, _)| key.as_str())
    }

    /// Forgets how finished changes went, but for the ones to `keep`.
    pub fn tidy(&mut self, keep: impl Fn(&str) -> bool) {
        self.work.retain(|key, work| *work == Work::Busy || keep(key));
    }

    /// Says that something couldn't even be asked for.
    pub fn fail(&mut self, key: &str, reason: String) {
        self.work.insert(key.to_string(), Work::Failed(reason, None));
    }

    pub fn forget(&mut self, key: &str) {
        self.work.remove(key);
    }

    /// What the last change of this setting was to be, and how it is going.
    pub fn attempt(&self, metric: Metric) -> Option<(&Value, &Work)> {
        Some((self.tried.get(&metric)?, self.work(metric.name())?))
    }

    /// What a setting is being changed to.
    pub fn wanted(&self, metric: Metric) -> Option<&Value> {
        self.jobs.values().rev().find_map(|job| job.sets.as_ref().filter(|(m, _)| *m == metric).map(|(_, v)| v))
    }

    /// Takes the answer to a request.
    pub fn answer(&mut self, id: u32, answer: Result<Done, Refusal>) {
        let Some(job) = self.jobs.remove(&id) else {
            return;
        };
        if let Some(turn) = job.turns {
            self.turned.push((turn, answer.clone().map_err(|refusal| refusal.reason)));
        }
        // A later change of the same thing is what counts.
        let latest = !self.jobs.values().any(|other| other.key == job.key);
        if let (Some((metric, value)), Ok(_)) = (job.sets, &answer)
            && latest
            && let Some(reading) = self.readings.get_mut(&metric)
        {
            // atmosd has read it back, and its reading may still be on the way.
            let reading = Rc::make_mut(reading);
            reading.values = [(String::new(), value)].into();
            reading.state = State::Ok;
        }
        // A VPN says something only if it isn't connected yet: it goes on in a terminal window.
        let goes_on = job.key.split(' ').next() == Some(Action::NetworkVpn.name());
        let goes_on = goes_on && answer.as_ref().is_ok_and(|done| !done.said.is_empty());
        if latest && goes_on {
            self.asked.retain(|asked| asked.call.key() != job.key);
        }
        if latest {
            if let Some(asked) = self.asked.iter_mut().find(|asked| asked.call.key() == job.key) {
                asked.done = Some(Instant::now());
            }
            self.work.insert(
                job.key,
                match answer {
                    Ok(done) if !done.would.is_empty() => Work::Would(done.would),
                    Ok(done) if !done.missed.is_empty() => Work::Partly(done.said, done.missed),
                    Ok(done) => Work::Done(done.said),
                    Err(refusal) => Work::Failed(refusal.reason, refusal.about),
                },
            );
        }
    }

    /// Whoever asked for this closed the prompt for the password. They know that it wasn't done, so
    /// there is nothing to say of it.
    pub fn dismissed(&mut self, id: u32) {
        let Some(job) = self.jobs.remove(&id) else { return };
        if !self.jobs.values().any(|other| other.key == job.key) {
            self.work.remove(&job.key);
        }
    }
}

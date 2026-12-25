//! What atmosd was asked to do, and how that is going.

use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use super::Feed;
use crate::metrics::call::Call;
use crate::metrics::link;
use crate::metrics::reading::State;
use crate::metrics::value::Value;
use crate::metrics::{Action, AtmosTrialsRow, Metric};
use crate::pages;

/// Why something wasn't even asked for, while atmosd is gone and once it is back.
pub const UNSENT: [&str; 2] = ["not connected to the Atmos service", "the Atmos service was not connected"];

/// How long after a change the rows that it is about are read again at most.
const READ_AGAIN: Duration = Duration::from_secs(2);

/// How a change or an action is going.
#[derive(Clone, PartialEq, Debug)]
pub enum Work {
    Busy,
    /// What atmosd had to say, which may be nothing.
    Done(String),
    /// Some of it was done, and some wasn't: what atmosd says of both.
    Partly(String),
    Failed(String),
}

/// A request whose answer is still to come.
pub(super) struct Job {
    pub(super) key: String,
    /// The setting it changes, and to what.
    sets: Option<(Metric, Value)>,
}

/// What was asked for with the switch or a picker of a row, until the row is read again.
pub(super) struct Asked {
    subject: String,
    call: Call,
    /// When atmosd said that it is done.
    done: Option<Instant>,
}

impl Feed {
    /// Changes a setting. Until atmosd answers, [`Feed::wanted`] is the new value.
    pub fn set(&mut self, metric: Metric, value: Value) {
        self.set_from(metric, self.value(metric).cloned(), value);
    }

    /// The same for one that isn't watched, by who knows what it is.
    pub fn set_from(&mut self, metric: Metric, was: Option<Value>, value: Value) {
        let ends = was.filter(|was| *was != value).map(|was| (self.end(metric, was), self.end(metric, value.clone())));
        self.put_back(metric, value);
        if let Some((was, now)) = ends {
            self.note(metric.name(), was, now);
        }
    }

    /// [`Feed::set`] without a way back, for what is one itself.
    pub fn put_back(&mut self, metric: Metric, value: Value) {
        let body = match (metric, &value) {
            // Whether to collect isn't the machine's, so it has a request of its own.
            (Metric::HistoryCollecting, _) => json!({"op": "metrics.collect", "value": value}),
            _ => json!({"op": "metrics.set", "key": metric.name(), "value": value}),
        };
        self.start(metric.name().to_string(), Some((metric, value)), body);
    }

    pub fn run(&mut self, call: &Call) {
        // What can't be taken back by a key would seem to be, if that went on to an older change.
        let slides = call.action == Action::DisplaysSetBrightness;
        if !slides && (pages::deed(call.action).is_some() || call.action == Action::AtmosReset) {
            self.made.clear();
            self.unmade.clear();
        }
        self.change(call);
    }

    /// [`Feed::run`] for what can be taken back, or is that itself.
    pub fn change(&mut self, call: &Call) {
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
        self.start(key, None, call.request());
    }

    /// What was asked for last with the control of a row that this is one choice of. It shows that at once, and
    /// until the row is read again, which is a moment after atmosd has done it.
    pub fn asked(&self, choice: &Call) -> Option<&Call> {
        let subject = choice.subject()?;
        self.asked.iter().find(|asked| asked.subject == subject && self.counts(asked)).map(|asked| &asked.call)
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

    /// Settles a change that atmosd takes back by itself unless it is kept.
    pub fn settle_trial(&mut self, name: &str, keep: bool) {
        if !keep {
            // Its picker shows what it was again.
            self.asked.retain(|asked| asked.call.key() != name);
        }
        let op = if keep { "trials.keep" } else { "trials.undo" };
        self.start(format!("trial {name}"), None, json!({"op": op, "key": name}));
    }

    /// Forgets how settling went for the changes that are no longer on trial. The next one of the
    /// same setting has nothing to do with it.
    pub fn forget_trials(&mut self, open: &[AtmosTrialsRow]) {
        self.work.retain(|key, work| {
            let name = key.strip_prefix("trial ");
            *work == Work::Busy || name.is_none_or(|name| open.iter().any(|trial| trial.name == name))
        });
    }

    /// The number of the next request, which no other one has.
    pub fn next_job(&self) -> u32 {
        self.last_job + 1
    }

    pub(super) fn start(&mut self, key: String, sets: Option<(Metric, Value)>, mut body: Json) {
        self.last_job += 1;
        if let Some((metric, value)) = &sets {
            self.tried.insert(*metric, value.clone());
        }
        let id = link::JOBS + self.last_job;
        body["id"] = json!(id);
        let sent = match &self.link {
            Some(link) => link.send(&body),
            None => {
                self.unsent.push(body);
                true
            }
        };
        if sent {
            self.jobs.insert(id, Job { key: key.clone(), sets });
            self.work.insert(key, Work::Busy);
        } else {
            // The banner over the page tells why.
            self.work.insert(key, Work::Failed(UNSENT[0].into()));
            self.missed(id);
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
        self.work.insert(key.to_string(), Work::Failed(reason));
    }

    /// Says how something is that needed no change.
    pub fn finish(&mut self, key: &str, said: &str) {
        self.work.insert(key.to_string(), Work::Done(said.into()));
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
    pub fn answer(&mut self, id: u32, answer: Result<String, String>) {
        let Some(job) = self.jobs.remove(&id) else {
            return;
        };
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
        let goes_on = goes_on && answer.as_ref().is_ok_and(|said| !said.is_empty());
        if answer.is_err() || goes_on {
            self.missed(id);
        }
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
                    Ok(said) => match pages::told_of_missed(&said) {
                        Some(told) => Work::Partly(told),
                        None => Work::Done(said),
                    },
                    Err(reason) => Work::Failed(reason),
                },
            );
        }
    }

    /// Whoever asked for this closed the prompt for the password. They know that it wasn't done, so
    /// there is nothing to say of it.
    pub fn dismissed(&mut self, id: u32) {
        let Some(job) = self.jobs.remove(&id) else { return };
        self.missed(id);
        if !self.jobs.values().any(|other| other.key == job.key) {
            self.work.remove(&job.key);
        }
    }
}

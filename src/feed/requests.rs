//! What atmosd was asked to do, and how that is going.

use serde_json::{Value as Json, json};

use super::Feed;
use super::page::{Spot, thing};
use crate::link::{self, Done, Refusal};
use atmos_protocol::view::{Call, Outcome, Place};

/// Why something wasn't even asked for. It is as true once atmosd is back.
pub(super) const UNSENT: &str = "The Atmos service was not connected.";

/// How a change or an action is going.
#[derive(Clone, PartialEq, Debug)]
pub enum Work {
    Busy,
    /// With what there is to say of it, which may be nothing.
    Done(Box<Outcome>),
    /// Why, and which of the things that were given is wrong, if one is.
    Failed(String, Option<String>),
}

impl Work {
    /// What went wrong, if anything did. Some of it may have been done.
    pub fn trouble(&self) -> Option<&str> {
        match self {
            Work::Failed(why, _) => Some(why),
            Work::Done(outcome) if outcome.short => Some(&outcome.says),
            _ => None,
        }
    }

    /// What it says of what it did, if that went well.
    pub fn said(&self) -> Option<&str> {
        match self {
            Work::Done(outcome) if !outcome.short && !outcome.says.is_empty() => Some(&outcome.says),
            _ => None,
        }
    }
}

/// A request whose answer is still to come.
pub(super) struct Job {
    pub(super) call: Call,
    at: Place,
    of: String,
}

/// Something that was asked for and is over.
#[derive(Clone, PartialEq, Debug)]
pub struct Finished {
    pub call: Call,
    pub work: Work,
    /// Where it was asked for, and what that is called.
    pub at: Place,
    pub of: String,
}

impl Feed {
    /// Asks for this. Until atmosd answers, its control shows what it is to be.
    pub fn run(&mut self, call: &Call) {
        // How it went when something else was done to the same thing is no news any more.
        let same = thing(&call.key);
        self.work.retain(|had, work| *work == Work::Busy || same.is_none() || thing(had) != same);
        self.start(call);
    }

    /// Whether it went off.
    pub(super) fn send(&self, body: &Json) -> bool {
        self.peer.as_ref().is_some_and(|peer| peer.send(body))
    }

    pub(super) fn start(&mut self, call: &Call) {
        self.last_job += 1;
        self.tried.insert(call.key.clone(), call.value.clone());
        let id = link::JOBS + self.last_job;
        let mut body = call.request();
        body["id"] = json!(id);
        if self.send(&body) {
            let (at, of) = self.asked_at(&call.key);
            self.work.insert(call.key.clone(), Work::Busy);
            self.jobs.insert(id, Job { call: call.clone(), at, of });
        } else {
            // The banner over the page tells why.
            self.work.insert(call.key.clone(), Work::Failed(UNSENT.into(), None));
        }
    }

    /// Where on the open page something is asked for, and what that is called.
    fn asked_at(&self, key: &str) -> (Place, String) {
        let found = self.page().and_then(|page| page.telling(key));
        let of = found.as_ref().map_or_else(|| self.open.label().into(), Spot::name);
        let mut at = found.map(|spot| spot.place()).unwrap_or_default();
        at.page = self.open.slug().into();
        (at, of)
    }

    /// What is over since this was called last.
    pub fn finished(&mut self) -> Vec<Finished> {
        std::mem::take(&mut self.finished)
    }

    /// How the change with this key is going.
    pub fn work(&self, key: &str) -> Option<&Work> {
        self.work.get(key)
    }

    /// How this very change is going, if it was the last of its kind.
    pub fn attempt(&self, call: &Call) -> Option<&Work> {
        self.work(&call.key).filter(|_| self.tried.get(&call.key) == Some(&call.value))
    }

    pub fn is_busy(&self, key: &str) -> bool {
        self.work(key) == Some(&Work::Busy)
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

    /// Takes the answer to a request.
    pub(super) fn answer(&mut self, id: u32, answer: Result<Done, Refusal>) {
        let Some(job) = self.jobs.remove(&id) else { return };
        // A later change of the same thing is what counts. Without a name each is about another, as those that undo the
        // last change.
        if !job.call.name.is_empty() && self.jobs.values().any(|other| other.call.key == job.call.key) {
            return;
        }
        let work = match answer {
            Ok(done) => Work::Done(done.outcome.unwrap_or_default()),
            Err(refusal) => Work::Failed(refusal.reason, refusal.about),
        };
        self.work.insert(job.call.key.clone(), work.clone());
        self.finished.push(Finished { call: job.call, work, at: job.at, of: job.of });
    }

    /// Whoever asked for this closed the prompt for the password. They know that it wasn't done, so
    /// there is nothing to say of it.
    pub(super) fn dismissed(&mut self, id: u32) {
        let Some(job) = self.jobs.remove(&id) else { return };
        if !self.jobs.values().any(|other| other.call.key == job.call.key) {
            self.work.remove(&job.call.key);
        }
    }

    /// Takes in that the connection is gone, and says whether something was still to be answered on it.
    pub(super) fn dropped(&mut self) -> bool {
        self.pictures.get_mut().unanswered();
        self.untold();
        // The dialog went with the connection.
        self.has_file(link::Chosen::Nothing);
        let unanswered: Vec<_> = self.jobs.keys().copied().collect();
        let unknown = "The Atmos service stopped before it answered, so this may not have happened.";
        for &id in &unanswered {
            self.answer(id, Err(unknown.into()));
        }
        !unanswered.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::JOBS;

    /// A feed that has asked for these.
    fn asked(calls: &[Call]) -> Feed {
        let mut feed = Feed::default();
        for (id, call) in (JOBS + 1..).zip(calls) {
            feed.work.insert(call.key.clone(), Work::Busy);
            feed.jobs.insert(id, Job { call: call.clone(), at: Place::default(), of: String::new() });
        }
        feed
    }

    fn call(name: &str) -> Call {
        Call { op: "metrics.set".into(), name: name.into(), key: name.into(), ..Call::default() }
    }

    #[test]
    fn nothing_is_asked_of_nobody() {
        let mut feed = Feed::default();
        feed.run(&call("audio.muted"));
        assert_eq!(feed.work("audio.muted"), Some(&Work::Failed(UNSENT.into(), None)));
    }

    #[test]
    fn of_several_changes_the_last_one_counts() {
        let mut feed = asked(&[call("audio.volume"), call("audio.volume")]);
        feed.answer(JOBS + 1, Err("No.".into()));
        assert!(feed.is_busy("audio.volume") && feed.finished().is_empty());
        feed.answer(JOBS + 2, Ok(Done::default()));
        assert_eq!(feed.work("audio.volume"), Some(&Work::Done(Box::default())));
        assert_eq!(feed.finished().len(), 1);

        // Those that undo the last change have no name, and each undoes another one.
        let undo = || Call { op: "changes.undo".into(), key: "changes.undo".into(), ..Call::default() };
        let mut feed = asked(&[undo(), undo()]);
        feed.answer(JOBS + 1, Ok(Done::default()));
        feed.answer(JOBS + 2, Ok(Done::default()));
        assert_eq!(feed.finished().len(), 2);
    }

    /// Who closes the prompt for the password knows that nothing was done.
    #[test]
    fn what_was_called_off_is_not_told() {
        let mut feed = asked(&[call("security.firewall")]);
        feed.dismissed(JOBS + 1);
        assert_eq!(feed.finished().len(), 0);
        assert_eq!(feed.work("security.firewall"), None);
    }

    #[test]
    fn what_was_not_answered_may_not_have_happened() {
        let mut feed = asked(&[call("audio.volume"), call("audio.muted")]);
        assert!(feed.dropped());
        for name in ["audio.volume", "audio.muted"] {
            assert!(feed.work(name).and_then(Work::trouble).is_some_and(|why| why.contains("may not have happened")));
        }
        assert!(!feed.dropped(), "there is nothing left to answer");
    }
}

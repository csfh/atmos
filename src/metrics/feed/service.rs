//! Reaching atmosd, and what is known of it while it is gone.

use std::path::PathBuf;
use std::rc::Rc;

use rune::Waker;
use serde_json::json;

use super::Feed;
use super::requests::{UNSENT, Work};
use crate::metrics::Metric;
use crate::metrics::link::{self, Link};
use crate::paths;
use atmos_metrics::State;

impl Feed {
    /// Lets this feed reach atmosd. `waker` is called when [`Feed::receive`] has news.
    pub fn connect(&mut self, waker: Waker) {
        self.connect_to(paths::socket(), waker);
    }

    /// `connect` with a socket of its own, for tests.
    pub fn connect_to(&mut self, socket: Option<PathBuf>, waker: Waker) {
        self.pictures.get_mut().wake = waker.clone();
        self.link = Some(Link::start(socket, waker));
    }

    /// Has atmosd read again what is shown, for somebody who comes back to the window. It leaves
    /// out what it read a moment ago and what takes a lot.
    pub fn refresh(&mut self) {
        let body = json!({"id": link::REFRESH, "op": "metrics.refresh"});
        match &self.link {
            // Without a connection everything is read once there is one.
            Some(link) => _ = link.send(&body),
            None => self.unsent.push(body),
        }
    }

    /// Why there is no atmosd, once that is known.
    pub fn lost(&self) -> Option<&str> {
        self.lost.as_deref()
    }

    /// Whether anything was read yet.
    pub fn heard(&self) -> bool {
        self.readings.iter().any(|(metric, r)| r.state != State::Pending && !self.dated.contains(metric))
    }

    /// Has atmosd start again. One that hangs can't be asked to, and systemd does it.
    pub fn restart(&mut self) {
        let body = json!({"id": link::REFRESH, "op": "daemon.restart"});
        match &self.link {
            Some(link) => _ = link.send(&body),
            None => self.unsent.push(body),
        }
        self.restarting = true;
    }

    /// Whether there is an atmosd that doesn't answer.
    pub fn hangs(&self) -> bool {
        self.lost.as_deref() == Some(link::HANGS)
    }

    /// Whether another version was installed since this one was started, which only that one gets on with.
    pub fn updated(&self) -> bool {
        self.lost.as_deref() == Some(link::UPDATED)
    }

    /// Whether somebody had it start again, and it isn't back yet.
    pub fn restarting(&self) -> bool {
        self.restarting
    }

    /// Notes that atmosd is there.
    pub(super) fn found(&mut self) {
        self.lost = None;
        for work in self.work.values_mut().filter(|work| matches!(work, Work::Failed(why) if why == UNSENT[0])) {
            *work = Work::Failed(UNSENT[1].into());
        }
    }

    /// Notes that atmosd is gone in all that was read. As it ends it takes back what is on trial, so
    /// there is nothing left to ask. If it has not ended, it says so again.
    pub(super) fn outdate(&mut self) {
        let all = self.readings.values_mut().chain(self.kept.values_mut());
        all.for_each(|r| Rc::make_mut(r).lose());
        if let Some(changes) = self.readings.get_mut(&Metric::AtmosChanges) {
            let rows = Rc::make_mut(changes).rows.iter_mut();
            rows.filter_map(|row| row.as_object_mut()).for_each(|row| _ = row.remove("until"));
        }
    }

    /// Loses atmosd, or finds it again without a reason, for tests.
    pub fn lose(&mut self, reason: Option<&str>) {
        match reason {
            Some(_) => self.outdate(),
            None => self.found(),
        }
        self.lost = reason.map(Into::into);
        self.restarting = false;
    }
}

//! Reaching atmosd, and what is known of it while it is gone.

use std::io::ErrorKind;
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

/// Where atmosd is and lives. Without a `state` directory it keeps no history.
pub struct Place {
    pub socket: Option<PathBuf>,
    pub atmosd: Option<PathBuf>,
    pub state: Option<PathBuf>,
    /// Start atmosd through systemd, as the installed service or a unit of its own, so that it isn't stopped along with the app.
    pub unit: bool,
}

impl Feed {
    /// Lets this feed reach atmosd. `waker` is called when [`Feed::receive`] has news.
    pub fn connect(&mut self, waker: Waker) {
        let place =
            Place { socket: paths::socket(), atmosd: crate::paths::atmosd(), state: paths::state(), unit: true };
        self.connect_to(place, waker);
    }

    /// `connect` with a place of its own, for tests.
    pub fn connect_to(&mut self, place: Place, waker: Waker) {
        self.pictures.get_mut().wake = waker.clone();
        self.link = Some(Link::start(place, waker));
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

    /// Looks for atmosd at once, rather than when it is time to.
    pub fn retry(&mut self) {
        self.retrying = true;
        if let Some(link) = &self.link {
            link.hurry();
        }
    }

    /// Has atmosd end. What keeps the connection starts it again. One that hangs can't be asked to.
    pub fn restart(&mut self) -> Result<(), String> {
        let body = json!({"id": link::REFRESH, "op": "daemon.stop"});
        match &self.link {
            Some(link) if self.hangs() => {
                link.end().map_err(|e| format!("The Atmos service can't be restarted: {e}"))?;
            }
            Some(link) => _ = link.send(&body),
            None => self.unsent.push(body),
        }
        self.restarting = true;
        Ok(())
    }

    /// Whether there is an atmosd that doesn't answer. Looking for it again doesn't help then.
    pub fn hangs(&self) -> bool {
        self.lost.as_deref() == Some(link::HANGS)
    }

    /// Whether another version was installed since this one was started, which only that one gets on with.
    pub fn updated(&self) -> bool {
        self.lost.as_deref() == Some(link::UPDATED)
    }

    /// Opens in a terminal what atmosd said lately. The window does that by itself, as it is of most
    /// use when atmosd is gone.
    pub fn show_log(&mut self) -> Result<(), String> {
        if self.link.is_none() {
            self.unsent.push(json!({"op": "log"}));
            return Ok(());
        }
        link::show_log().map_err(|e| match e.kind() {
            ErrorKind::NotFound => "The log can't be shown: Omarchy's command that opens a terminal is missing.".into(),
            _ => format!("The log can't be shown: {e}"),
        })
    }

    /// Whether it is gone because somebody had it end.
    pub fn restarting(&self) -> bool {
        self.restarting
    }

    pub fn retrying(&self) -> bool {
        self.retrying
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
        self.retrying = false;
    }
}

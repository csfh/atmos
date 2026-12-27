//! Notifications about changes whose row is out of sight.

use atmos_protocol::Hub;
use atmos_protocol::view::{Call, Place};

use super::AppState;
use crate::feed::{Finished, Work};

/// Tells how something went whose page isn't open any more. On its page a row says it.
#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    /// The key of what it is about.
    pub key: String,
    /// Where that is, and what it is called.
    pub at: Place,
    pub of: String,
    pub text: String,
    pub failed: bool,
    /// What takes it back. It is offered where there is nothing else to see of it.
    pub back: Option<Call>,
    /// When it goes away, on Rune's clock. A failure stays until it is closed. For all else the next frame
    /// sets it.
    pub until: Option<f64>,
}

impl Toast {
    pub fn page(&self) -> Hub {
        Hub::from_slug(&self.at.page).unwrap_or_default()
    }
}

/// How long a toast stays, and how many there are at most.
const TOAST: f64 = 8.0;
const TOASTS: usize = 3;

/// What is told of changes whose row is out of sight.
#[derive(Default)]
pub struct Toasts {
    /// The latest last.
    pub all: Vec<Toast>,
    /// The pointer is on the toasts, so they stay.
    pub held: bool,
    /// So is the keyboard, and the pointer hasn't moved since.
    pub reached: bool,
    /// Whether something held them when it was last looked.
    pub waited: bool,
}

impl AppState {
    /// Tells something, in place of what was told of the same before.
    pub(super) fn toast(&mut self, toast: Toast) {
        self.toasts.all.retain(|had| had.key != toast.key);
        self.toasts.all.push(toast);
        let extra = self.toasts.all.len().saturating_sub(TOASTS);
        self.toasts.all.drain(..extra);
    }

    /// Tells how something went that no row of the open page tells of.
    pub(super) fn tell_of(&mut self, over: &Finished) {
        let (mut toast, elsewhere) = match &over.work {
            Work::Failed(why, _) => (Toast::about(over, why, true), false),
            Work::Done(outcome) => {
                let elsewhere = outcome.says.is_empty();
                let says = if elsewhere { &outcome.elsewhere } else { &outcome.says };
                let mut toast = Toast::about(over, says, outcome.short);
                if let Some(at) = &outcome.at {
                    (toast.key, toast.at, toast.of) = (at.key.clone(), at.clone(), outcome.of.clone());
                }
                (toast, elsewhere)
            }
            Work::Busy => return,
        };
        // What was undone is told also where it is seen: it may be far down the page.
        let undone = over.call.name.is_empty();
        let seen = match elsewhere {
            true => toast.page() == self.active_hub,
            false => !undone && self.feed.page().is_some_and(|page| page.telling(&over.call.key).is_some()),
        };
        if toast.text.is_empty() || seen {
            return;
        }
        if toast.at.page.is_empty() {
            toast.at.page = self.active_hub.slug().into();
        }
        self.toast(toast);
    }

    /// Takes away the toasts whose time is up. They wait for the pointer or the keyboard to leave them, and for
    /// whoever is in another window. Says whether anything changed, and in how many seconds to look again.
    pub fn tell(&mut self, clock: f64) -> (bool, Option<f64>) {
        let had = self.toasts.all.len();
        let new = |toast: &&mut Toast| !toast.failed && toast.until.is_none();
        self.toasts.all.iter_mut().filter(new).for_each(|toast| toast.until = Some(clock + TOAST));
        let wait = self.toasts.held || self.toasts.reached || self.away;
        if std::mem::replace(&mut self.toasts.waited, wait) || wait {
            // Once that is over there is still a moment to read on.
            self.toasts.all.iter_mut().for_each(|t| t.until = t.until.map(|until| until.max(clock + TOAST / 2.0)));
        }
        self.toasts.all.retain(|toast| toast.until.is_none_or(|until| until > clock));
        self.toasts.held &= !self.toasts.all.is_empty();
        self.toasts.reached &= !self.toasts.all.is_empty();
        let next = self.toasts.all.iter().filter_map(|toast| toast.until).reduce(f64::min).map(|until| until - clock);
        (had != self.toasts.all.len(), next)
    }

    /// Takes back what a toast tells of.
    pub fn undo_told(&mut self, toast: &Toast) {
        self.toasts.all.retain(|other| other.key != toast.key);
        if let Some(back) = &toast.back {
            self.run(back);
        }
    }

    /// Opens the page a toast is about, at what it is about. That takes the toast over, and tells the same.
    pub fn follow(&mut self, toast: &Toast) {
        self.open(toast.page());
        self.toasts.all.retain(|other| other.key != toast.key);
        self.arrive_at(toast.at.clone());
    }
}

impl Toast {
    fn about(over: &Finished, text: &str, failed: bool) -> Toast {
        let (key, at, of) = (over.call.key.clone(), over.at.clone(), over.of.clone());
        Toast { key, at, of, text: text.into(), failed, back: None, until: None }
    }
}

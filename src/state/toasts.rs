//! Notifications about changes whose row is out of sight.

use super::AppState;
use crate::hub::Hub;
use crate::metrics::Work;
use crate::pages::{self, Item};

/// Tells how something went whose page isn't open any more. On its page a row says it.
#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    /// The key of what it is about.
    pub key: String,
    pub hub: Hub,
    pub text: String,
    pub failed: bool,
    /// When it goes away, on Rune's clock. A failure stays until it is closed. For all else the next frame
    /// sets it.
    pub until: Option<f64>,
}

/// How long a toast stays, and how many there are at most.
const TOAST: f64 = 8.0;

const TOASTS: usize = 3;

/// The key of the one that tells about a favorite.
pub const STARRED: &str = "favorite";

impl AppState {
    /// Whether a list of this page has a row that says how this went.
    fn has_row(&self, key: &str) -> bool {
        let lists = pages::of(self.active_hub).iter().flat_map(|section| section.items);
        let mut lists = lists.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        lists.any(|list| list.entries(self).iter().any(|entry| entry.work_keys().any(|own| own == key)))
    }

    /// Tells about what was left and has finished, and takes away the toasts whose time is up.
    /// They wait for the pointer or the keyboard to leave them, and for whoever is in another window.
    /// Says whether anything changed, and in how many seconds to look again.
    pub fn tell(&mut self, clock: f64) -> (bool, Option<f64>) {
        let had = self.toasts.clone();
        let done: Vec<_> =
            self.left.keys().filter(|key| self.metrics.work(key) != Some(&Work::Busy)).cloned().collect();
        for key in done {
            if self.left.get(&key) == Some(&self.active_hub) && self.has_row(&key) {
                // The row says why it failed. If it went well the row is about to go.
                if matches!(self.metrics.work(&key), Some(Work::Failed(_) | Work::Partly(_)) | None) {
                    self.left.remove(&key);
                }
                continue;
            }
            let Some(hub) = self.left.remove(&key) else { continue };
            let (text, failed) = match self.metrics.work(&key) {
                Some(Work::Failed(reason) | Work::Partly(reason)) => (reason.clone(), true),
                Some(Work::Done(said)) if !said.is_empty() => (said.clone(), false),
                _ => continue,
            };
            self.toasts.retain(|toast| toast.key != key);
            self.toasts.push(Toast { key, hub, text, failed, until: (!failed).then_some(clock + TOAST) });
        }
        let over = |key: &&String| self.metrics.work(key) != Some(&Work::Busy);
        for key in self.taken.keys().filter(over).cloned().collect::<Vec<_>>() {
            let Some((hub, said)) = self.taken.remove(&key) else { continue };
            let (text, failed) = match self.metrics.work(&key) {
                // Its row says so.
                Some(Work::Failed(_)) if pages::place_of(self.active_hub, &key).is_some() || self.has_row(&key) => {
                    continue;
                }
                // Not all that a profile changed could be put back.
                Some(Work::Failed(reason) | Work::Partly(reason)) => (reason.clone(), true),
                // It was called off.
                None => continue,
                _ => (said, false),
            };
            self.toasts.retain(|toast| toast.key != key);
            self.toasts.push(Toast { key, hub, text, failed, until: (!failed).then_some(clock + TOAST) });
        }
        let extra = self.toasts.len().saturating_sub(TOASTS);
        self.toasts.drain(..extra);
        let new = |toast: &&mut Toast| !toast.failed && toast.until.is_none();
        self.toasts.iter_mut().filter(new).for_each(|toast| toast.until = Some(clock + TOAST));
        let wait = self.toasts_held || self.toasts_reached || self.away;
        if std::mem::replace(&mut self.toasts_waited, wait) || wait {
            // Once that is over there is still a moment to read on.
            self.toasts.iter_mut().for_each(|t| t.until = t.until.map(|until| until.max(clock + TOAST / 2.0)));
        }
        self.toasts.retain(|toast| toast.until.is_none_or(|until| until > clock));
        self.toasts_held &= !self.toasts.is_empty();
        self.toasts_reached &= !self.toasts.is_empty();
        let next = self.toasts.iter().filter_map(|toast| toast.until).reduce(f64::min).map(|until| until - clock);
        let seen = |toasts: &[Toast]| toasts.iter().map(|t| (t.key.clone(), t.text.clone())).collect::<Vec<_>>();
        (seen(&had) != seen(&self.toasts), next)
    }
}

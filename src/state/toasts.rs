//! Notifications about changes whose row is out of sight.

use std::collections::BTreeMap;

use super::AppState;
use crate::hub::Hub;
use crate::metrics::{Done, Turn, Work, made_with};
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

/// The key of the one that says why the last change couldn't be undone or made again.
const LAST: &str = "last change";

/// What is told of changes whose row is out of sight.
#[derive(Default)]
pub struct Toasts {
    /// What was still under way when its page was left, by key, and that page.
    pub left: BTreeMap<String, Hub>,
    /// What the open page won't show once it is done, by key: its page, and what to say then.
    pub telling: BTreeMap<String, (Hub, String)>,
    /// How that went, the latest last.
    pub all: Vec<Toast>,
    /// The pointer is on the toasts, so they stay.
    pub held: bool,
    /// So is the keyboard, and the pointer hasn't moved since.
    pub reached: bool,
    /// Whether something held them when it was last looked.
    pub waited: bool,
}

impl AppState {
    /// Whether a list of this page has a row that says how this went.
    fn has_row(&self, key: &str) -> bool {
        let lists = pages::of(self.active_hub).iter().flat_map(|section| section.items);
        let mut lists = lists.filter_map(|item| if let Item::List(list) = item { Some(list) } else { None });
        lists.any(|list| list.entries(self).iter().any(|entry| entry.work_keys().any(|own| own == key)))
    }

    /// Tells something, in place of what was told of the same before.
    fn toast(&mut self, key: String, hub: Hub, text: String, failed: bool) {
        self.toasts.all.retain(|toast| toast.key != key);
        self.toasts.all.push(Toast { key, hub, text, failed, until: None });
    }

    /// Tells what was undone or made again by a key, which may be far from the open page.
    fn tell_turned(&mut self, turn: Turn, answer: Result<Done, String>) {
        let done = match answer {
            Ok(done) => done,
            Err(reason) => return self.toast(LAST.into(), Hub::Changes, reason, true),
        };
        let Some(change) = done.change else { return };
        let told = pages::told(self, (&*change).into());
        let key = made_with(&change);
        // Of a setting, the title of the notification is its name.
        let named = pages::place_of(told.hub, &key).is_some();
        let said = told.turned(turn);
        let said = if named { said } else { format!("{}: {said}", told.name()) };
        // Not all that a profile changed may be possible any more.
        match pages::told_of_missed(&done.said) {
            Some(missed) => self.toast(key, told.hub, missed, true),
            None => self.toast(key, told.hub, said, false),
        }
    }

    /// Tells about what was left and has finished, and takes away the toasts whose time is up.
    /// They wait for the pointer or the keyboard to leave them, and for whoever is in another window.
    /// Says whether anything changed, and in how many seconds to look again.
    pub fn tell(&mut self, clock: f64) -> (bool, Option<f64>) {
        let had = self.toasts.all.clone();
        let done: Vec<_> =
            self.toasts.left.keys().filter(|key| self.metrics.work(key) != Some(&Work::Busy)).cloned().collect();
        for key in done {
            if self.toasts.left.get(&key) == Some(&self.active_hub) && self.has_row(&key) {
                // The row says why it failed. If it went well the row is about to go.
                if matches!(self.metrics.work(&key), Some(Work::Failed(..) | Work::Partly(_)) | None) {
                    self.toasts.left.remove(&key);
                }
                continue;
            }
            let Some(hub) = self.toasts.left.remove(&key) else { continue };
            let (text, failed) = match self.metrics.work(&key) {
                Some(Work::Failed(reason, _) | Work::Partly(reason)) => (reason.clone(), true),
                Some(Work::Done(said)) if !said.is_empty() => (said.clone(), false),
                _ => continue,
            };
            self.toast(key, hub, text, failed);
        }
        let over = |key: &&String| self.metrics.work(key) != Some(&Work::Busy);
        for key in self.toasts.telling.keys().filter(over).cloned().collect::<Vec<_>>() {
            let Some((hub, said)) = self.toasts.telling.remove(&key) else { continue };
            let (text, failed) = match self.metrics.work(&key) {
                // Its row says so.
                Some(Work::Failed(..)) if pages::place_of(self.active_hub, &key).is_some() || self.has_row(&key) => {
                    continue;
                }
                Some(Work::Failed(reason, _) | Work::Partly(reason)) => (reason.clone(), true),
                // It was called off.
                None => continue,
                _ => (said, false),
            };
            self.toast(key, hub, text, failed);
        }
        for (turn, answer) in self.metrics.turned() {
            self.tell_turned(turn, answer);
        }
        let extra = self.toasts.all.len().saturating_sub(TOASTS);
        self.toasts.all.drain(..extra);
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
        let seen = |toasts: &[Toast]| toasts.iter().map(|t| (t.key.clone(), t.text.clone())).collect::<Vec<_>>();
        (seen(&had) != seen(&self.toasts.all), next)
    }
}

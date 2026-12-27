//! The window's side of the metrics: what was read, and the changes under way.

mod charts;
mod opening;
mod pictures;
mod readings;
mod requests;
mod service;
mod turning;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use serde_json::Value as Json;

pub use pictures::Picture;
pub use requests::{UNSENT, Work};
pub use service::Place;
pub use turning::{Turn, Turned, made_with};

use super::Metric;
use super::link::{self, Link, News};
use atmos_metrics::Reading;
use atmos_metrics::Value;
use atmos_metrics::{Chart, History};
use pictures::Pictures;
use requests::{Asked, Job};

/// The latest reading of every metric being watched, and the changes under way. The default is not
/// connected, so a test that builds an `AppState` never starts or reaches atmosd.
#[derive(Default)]
pub struct Feed {
    /// Each is replaced or copied to change it, so one that is held elsewhere stays as it was.
    readings: BTreeMap<Metric, Rc<Reading>>,
    /// What was read last of those that aren't watched now. A page that is opened again shows it at once.
    kept: BTreeMap<Metric, Rc<Reading>>,
    /// The watched ones that are still what was kept.
    dated: BTreeSet<Metric>,
    /// What was read of sound while that is started again, which shows once it has been.
    held: BTreeMap<Metric, Reading>,
    /// The open charts, or why there is none.
    history: BTreeMap<Metric, Result<History, String>>,
    pub(super) charts: Vec<Chart>,
    /// What has arrived of another time span, until all of it is there.
    coming: BTreeMap<Metric, Result<History, String>>,
    /// The charts that were open before, as they were then.
    kept_charts: BTreeMap<Metric, History>,
    /// What [`Feed::look_back`] asked for, once it is there.
    past: Option<History>,
    /// Drawing the page is what asks for them.
    pictures: RefCell<Pictures>,
    /// What [`Feed::last_window`] tells once.
    last_window: Option<String>,
    /// When to ask for the charts again, on Rune's clock.
    charts_due: f64,
    jobs: BTreeMap<u32, Job>,
    last_job: u32,
    work: BTreeMap<String, Work>,
    asked: Vec<Asked>,
    /// What was undone or made again since this was looked at last.
    turned: Vec<Turned>,
    /// What each setting was last asked to be, whatever came of it.
    tried: BTreeMap<Metric, Value>,
    /// What a setting is about to be, which isn't asked for yet.
    pub ahead: Option<(Metric, Value)>,
    /// Whether what arrived last had been waited for, with placeholders where it is now.
    pub awaited: bool,
    /// Whether [`Feed::put`] has put in a reading since.
    given: bool,
    /// Why atmosd isn't there.
    lost: Option<String>,
    /// Whether somebody asked to look for it again, and there is no answer yet.
    retrying: bool,
    /// Whether somebody had atmosd end, and it isn't back yet.
    restarting: bool,
    pub(super) link: Option<Link>,
    /// Without a connection, what would have been sent.
    pub unsent: Vec<Json>,
}

impl Feed {
    /// Takes in what has arrived. True when it says something new, and not only that a reading was
    /// taken again: most are the same as before, and drawing the page for them would be for nothing.
    pub fn receive(&mut self) -> bool {
        let news = self.link.as_ref().map(Link::take).unwrap_or_default();
        let mut changed = std::mem::take(&mut self.given);
        self.awaited = false;
        let mut drawn = false;
        for item in news {
            match item {
                News::Reading(metric, reading) if self.holds(metric) => {
                    self.held.insert(metric, reading);
                }
                News::Reading(metric, reading) => changed |= self.take_in(metric, reading),
                News::History(metric, history) => {
                    // An answer about another span is late.
                    let asked = self.charts.iter().find(|c| c.metric == metric);
                    let fits = history.as_ref().map_or(true, |h| asked.is_some_and(|c| h.fits(c)));
                    if asked.is_some() && fits {
                        self.coming.insert(metric, history);
                    }
                }
                News::Past(history) => {
                    self.past = Some(history);
                    changed = true;
                }
                News::LastWindow(text) => self.last_window = Some(text),
                News::Pictures(found) => drawn |= self.pictures.get_mut().take_in(found),
                News::Answer(id, answer) => {
                    self.answer(id, answer);
                    changed = true;
                }
                News::Dismissed(id) => {
                    self.dismissed(id);
                    changed = true;
                }
                News::Connected => {
                    self.found();
                    self.retrying = false;
                    self.restarting = false;
                    changed = true;
                }
                News::Lost(reason) => {
                    changed = true;
                    self.outdate();
                    // The first time is what was asked for. After that it failed to start, or still hangs.
                    self.restarting &= reason != link::HANGS && (self.lost.is_none() || self.hangs());
                    self.lost = Some(reason);
                    self.retrying = false;
                }
                News::Dropped => {
                    changed |= !self.jobs.is_empty();
                    self.pictures.get_mut().unanswered();
                    let unknown = "the Atmos service stopped before it answered, so this may not have happened";
                    for id in self.jobs.keys().copied().collect::<Vec<_>>() {
                        self.answer(id, Err(unknown.into()));
                    }
                }
            }
        }
        if !self.restarts_audio() {
            for (metric, reading) in std::mem::take(&mut self.held) {
                changed |= self.take_in(metric, reading);
            }
        }
        // The charts go over to another time span together. One by one, some would still show the old one.
        let old = |c: &Chart| matches!(self.history.get(&c.metric), Some(Ok(history)) if !history.fits(c));
        if !self.charts.iter().any(|c| old(c) && !self.coming.contains_key(&c.metric)) {
            for (metric, history) in std::mem::take(&mut self.coming) {
                self.awaited |= self.history.insert(metric, history).is_none();
                changed = true;
            }
        }
        if changed {
            self.pictures.get_mut().outdate();
        }
        changed || drawn
    }
}

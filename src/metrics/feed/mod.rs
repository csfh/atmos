//! The window's side of the metrics: what was read, and the changes under way.

mod charts;
mod files;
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
pub use requests::Work;
pub use turning::{Turn, Turned, made_with};

use super::Metric;
use super::link::{Chosen, Link, News};
use atmos_metrics::{Chart, History, Reading, Value};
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
    /// What [`Feed::file`] tells once.
    file: Option<Chosen>,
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
    ahead: Option<(Metric, Value)>,
    /// Whether what arrived last had been waited for, with placeholders where it is now.
    awaited: bool,
    /// Whether [`Feed::put`] has put in a reading since.
    given: bool,
    /// Why atmosd isn't there.
    lost: Option<String>,
    /// Whether somebody had atmosd start again, and it isn't back yet.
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
        let (mut changed, mut drawn) = (std::mem::take(&mut self.given), false);
        self.awaited = false;
        for item in news {
            // Pictures only add to what is drawn.
            let new = if matches!(item, News::Pictures(_)) { &mut drawn } else { &mut changed };
            *new |= self.hear(item);
        }
        if !self.restarts_audio() {
            for (metric, reading) in std::mem::take(&mut self.held) {
                changed |= self.take_in(metric, reading);
            }
        }
        changed |= self.show_charts();
        if changed {
            self.pictures.get_mut().outdate();
        }
        changed || drawn
    }

    /// Takes in one thing that atmosd or the connection says. True when it is something new.
    fn hear(&mut self, news: News) -> bool {
        match news {
            News::Reading(metric, reading) if self.holds(metric) => {
                self.held.insert(metric, reading);
                return false;
            }
            News::Reading(metric, reading) => return self.take_in(metric, reading),
            News::History(metric, history) => {
                // An answer about another span is late.
                let asked = self.charts.iter().find(|c| c.metric == metric);
                let fits = history.as_ref().map_or(true, |h| asked.is_some_and(|c| h.fits(c)));
                if asked.is_some() && fits {
                    self.coming.insert(metric, history);
                }
                return false;
            }
            News::LastWindow(text) => {
                self.last_window = Some(text);
                return false;
            }
            News::Pictures(found) => return self.pictures.get_mut().take_in(found),
            News::Past(history) => self.past = Some(history),
            News::File(chosen) => self.has_file(chosen),
            News::Answer(id, answer) => self.answer(id, answer),
            News::Dismissed(id) => self.dismissed(id),
            News::Connected => {
                self.found();
                self.restarting = false;
            }
            News::Lost(reason) => {
                self.outdate();
                self.restarting = false;
                self.lost = Some(reason);
            }
            News::Dropped => {
                self.pictures.get_mut().unanswered();
                // The dialog went with the connection.
                self.has_file(Chosen::Nothing);
                let unanswered: Vec<_> = self.jobs.keys().copied().collect();
                let unknown = "the Atmos service stopped before it answered, so this may not have happened";
                for &id in &unanswered {
                    self.answer(id, Err(unknown.into()));
                }
                return !unanswered.is_empty();
            }
        }
        true
    }

    /// Has the charts go over to another time span together. One by one, some would still show the old one.
    fn show_charts(&mut self) -> bool {
        let old = |c: &Chart| matches!(self.history.get(&c.metric), Some(Ok(history)) if !history.fits(c));
        if self.charts.iter().any(|c| old(c) && !self.coming.contains_key(&c.metric)) {
            return false;
        }
        let coming = std::mem::take(&mut self.coming);
        let any = !coming.is_empty();
        for (metric, history) in coming {
            self.awaited |= self.history.insert(metric, history).is_none();
        }
        any
    }
}

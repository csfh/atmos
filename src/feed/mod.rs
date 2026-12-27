//! What the window has of atmosd: the pages as they are, what is around them, and what atmosd was asked to do.
//!
//! A thread holds the connection: it looks for an atmosd that is gone, says which page is open, and wakes the window
//! when there is something new. Changes go the same way. Each is answered once the page says what it did.

mod charts;
mod controls;
mod drawn;
mod files;
mod opening;
mod page;
mod pictures;
mod questions;
mod requests;
mod searching;
mod service;
mod turning;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub use crate::link::{Chosen, Done, Fetched, JOBS, Lost, News, Peer, QUESTIONS, Refusal, heard};
pub use drawn::Drawn;
pub use page::{Item, Page, Section, Spot};
pub use pictures::Picture;
pub use requests::{Finished, Work};
pub use turning::Turn;

use crate::link;
use atmos_protocol::Hub;
use atmos_protocol::view::{Call, Found, Frame, Plot, Sought};
use pictures::Pictures;
use questions::Questions;
use requests::Job;
use serde_json::Value as Json;

/// The default is not connected, so a test that builds an `AppState` never starts or reaches atmosd.
#[derive(Default)]
pub struct Feed {
    open: Hub,
    /// Each page as it was last. One that is opened again shows that at once.
    pages: BTreeMap<Hub, Page>,
    /// What is around the pages.
    frame: Frame,
    /// Whether that was ever told, and whether it was on this connection.
    known: bool,
    heard: bool,
    /// What the search finds, and what those of the lists of the open page do, by the keys of the lists.
    search: Option<String>,
    found: Found,
    sought: BTreeMap<String, Sought>,
    seeking: BTreeMap<String, String>,
    questions: Questions,
    /// The charts that were told last, by what they are of.
    charts: BTreeMap<String, Plot>,
    /// Drawing the page is what asks for them.
    pictures: RefCell<Pictures>,
    /// What [`Feed::last_window`] tells once.
    last_window: Option<String>,
    /// What [`Feed::file`] tells once.
    file: Option<Chosen>,
    jobs: BTreeMap<u32, Job>,
    last_job: u32,
    work: BTreeMap<String, Work>,
    /// What the last change with each of these keys was to.
    tried: BTreeMap<String, Json>,
    /// What was over since this was looked at last.
    finished: Vec<Finished>,
    /// What a control is about to ask for.
    ahead: Option<Call>,
    /// Whether what arrived last had been waited for, with placeholders where it is now.
    awaited: bool,
    /// Whether something was taken in that isn't drawn yet.
    given: bool,
    /// Why atmosd isn't there.
    lost: Option<Lost>,
    /// Whether somebody had atmosd start again, and it isn't back yet.
    restarting: bool,
    peer: Option<Box<dyn Peer>>,
}

impl Feed {
    /// The open page, or None while nothing of it is known.
    pub fn page(&self) -> Option<&Page> {
        self.pages.get(&self.open)
    }

    /// All items of the open page, in their order.
    pub fn items(&self) -> impl Iterator<Item = &Rc<Item>> {
        self.page().into_iter().flat_map(Page::items)
    }

    /// What is around the pages.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Opens a page.
    pub fn show(&mut self, page: Hub) {
        if let Some(had) = self.pages.get_mut(&self.open) {
            had.leave();
        }
        self.open = page;
        (self.sought, self.seeking) = Default::default();
        self.pictures.get_mut().turn_to(page);
        if let Some(peer) = &self.peer {
            peer.show(page);
        }
    }

    /// Has pages read ahead, as one of them is likely to be opened next.
    pub fn near(&self, pages: &[Hub]) {
        self.send(&link::near(pages));
    }

    /// Whether what arrived last had been waited for, with placeholders where it is now.
    pub fn awaited(&self) -> bool {
        self.awaited
    }

    /// Takes in what has arrived before anybody looks for it. Whoever does next is told of it.
    pub fn catch_up(&mut self) {
        let news = self.receive();
        self.given |= news;
    }

    /// Takes in what has arrived. True when the window is to be drawn for it.
    pub fn receive(&mut self) -> bool {
        let news = self.peer.as_ref().map(|peer| peer.take()).unwrap_or_default();
        let (mut changed, mut drawn) = (std::mem::take(&mut self.given), false);
        self.awaited &= changed;
        for item in news {
            // Pictures only add to what is drawn.
            let new = if matches!(item, News::Pictures(_)) { &mut drawn } else { &mut changed };
            *new |= self.hear(item);
        }
        if changed {
            self.pictures.get_mut().outdate();
        }
        changed || drawn
    }

    /// Takes in one thing that atmosd or the connection says. True when it is something new.
    fn hear(&mut self, news: News) -> bool {
        match news {
            News::Page(update) => {
                let Some(hub) = Hub::from_slug(&update.page).filter(|&hub| hub == self.open) else { return false };
                self.awaited |= self.pages.entry(hub).or_default().take_in(update);
            }
            News::Charts(all) => self.charts = all.into_iter().map(|chart| (chart.metric.clone(), chart)).collect(),
            News::Frame(frame) => {
                self.frame = *frame;
                (self.known, self.heard) = (true, true);
                self.forget_turned();
            }
            News::Found(found) => self.found = *found,
            News::Sought(sought) => return self.hear_sought(sought),
            News::Told(id, answer) => return self.told(id, &answer),
            News::LastWindow(text) => {
                self.last_window = Some(text);
                return false;
            }
            News::Pictures(found) => return self.pictures.get_mut().take_in(found),
            News::File(chosen) => self.has_file(chosen),
            News::Answer(id, answer) => self.answer(id, answer),
            News::Dismissed(id) => self.dismissed(id),
            News::Connected => self.is_there(),
            News::Lost(why) => self.lose(why),
            News::Dropped => return self.dropped(),
        }
        true
    }
}

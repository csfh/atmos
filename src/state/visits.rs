//! Which page is open, and how one gets there and back.

use std::collections::BTreeMap;

use atmos_protocol::Hub;
use atmos_protocol::view::Place;
use rune::TextEdit;

use super::{AppState, Arrival, Charts, Goal, Hand, Landing, Long, Look, Overlay, Page, Still};

/// How many pages the way back remembers.
const VISITS: usize = 50;

/// A page as it was left.
pub struct Visit {
    pub hub: Hub,
    scrolled: f32,
    shown: BTreeMap<String, usize>,
    /// What its lists were searched for.
    searches: Vec<(String, String)>,
    /// The element that led away from it.
    by: Option<String>,
}

/// The way back, and the one on from there.
#[derive(Default)]
pub struct Trail {
    /// The pages that were left, the latest last, and those that going back left.
    pub behind: Vec<Visit>,
    pub ahead: Vec<Visit>,
    /// The keyboard is walking from page to page, which counts as one way.
    pub walking: bool,
}

impl AppState {
    pub fn open(&mut self, hub: Hub) {
        if self.active_hub != hub {
            if !self.trail.walking {
                self.trail.behind.push(self.visit());
                let extra = self.trail.behind.len().saturating_sub(VISITS);
                self.trail.behind.drain(..extra);
            }
            self.trail.ahead.clear();
        }
        self.trail.walking = false;
        self.show(hub);
    }

    /// Does what another start of Atmos asked for. A dialog comes first: what is typed in it would be lost.
    /// Says whether it did.
    pub fn go_as_asked(&mut self) -> bool {
        if matches!(self.overlay, Some(Overlay::Dialog(_))) {
            return false;
        }
        let Some(goal) = self.goal.take() else { return false };
        self.clear_search();
        (self.menu.editing, self.menu.context, self.overlay) = (None, None, None);
        match goal {
            Goal::Page(hub) if hub == self.active_hub => {}
            Goal::Page(hub) => {
                self.open(hub);
                self.arrival.landing = Some(Landing::Start);
                self.arrival.fetching = true;
            }
            Goal::Search(words) => self.look_for(&words),
        }
        true
    }

    /// Opens a place that an element `by` this key on the page leads to. The focus goes along, and back to it.
    pub fn lead(&mut self, place: &Place, by: &str) {
        let left = self.active_hub;
        let Some(hub) = Hub::from_slug(&place.page) else { return };
        self.open(hub);
        if let Some(visit) = self.trail.behind.last_mut().filter(|visit| left != hub && visit.hub == left) {
            visit.by = Some(by.into());
        }
        self.arrive_at(place.clone());
    }

    /// `open` for the next page or the one before, on the way to another.
    pub fn walk(&mut self, hub: Hub) {
        self.open(hub);
        self.trail.walking = true;
        // It goes on to one beside it.
        let at = Hub::ALL.iter().position(|&h| h == hub).unwrap_or(0);
        let beside = [at.checked_sub(1), Some(at + 1)].into_iter().flatten();
        self.feed.near(&beside.filter_map(|i| Hub::ALL.get(i).copied()).collect::<Vec<_>>());
    }

    fn visit(&self) -> Visit {
        // Of what is typed only the searches of its lists, never what a dialog asks for.
        let searches = self.form.fields.iter().filter(|(key, edit)| key.starts_with("list ") && !edit.text.is_empty());
        let searches = searches.map(|(key, edit)| (key.clone(), edit.text.clone())).collect();
        Visit {
            hub: self.active_hub,
            scrolled: self.scroll.at.get()[0],
            shown: self.long.shown.clone(),
            searches,
            by: None,
        }
    }

    /// Goes to the page that was left last, as it was, or on again to the one that this left.
    pub fn go_back(&mut self, on: bool) {
        let here = self.visit();
        let (from, to) = if on {
            (&mut self.trail.ahead, &mut self.trail.behind)
        } else {
            (&mut self.trail.behind, &mut self.trail.ahead)
        };
        let Some(visit) = from.pop() else { return };
        to.push(here);
        self.trail.walking = false;
        self.show(visit.hub);
        self.long.shown = visit.shown;
        self.form.fields.extend(visit.searches.into_iter().map(|(list, text)| (list, TextEdit::new(&text))));
        self.scroll.resume = Some(visit.scrolled);
        self.arrival.landing = Some(visit.by.map_or(Landing::Start, Landing::At));
    }

    fn show(&mut self, hub: Hub) {
        self.scroll.resume = None;
        if self.active_hub != hub {
            self.settle_nudge();
            // The page tells by itself how these went.
            let (here, toasts) =
                std::mem::take(&mut self.toasts.all).into_iter().partition::<Vec<_>, _>(|toast| toast.page() == hub);
            self.toasts.all = toasts;
            self.active_hub = hub;
            self.feed.tidy(|key| here.iter().any(|toast| toast.key == key));
            self.know();
            self.leave_page();
            self.feed.show(hub);
            // What was read before is there as the page opens. A frame later, it would first be drawn with nothing.
            self.feed.wait_for_page();
        }
        // Return may still be held, and the focus on its way.
        let Arrival { pressed, fetching, .. } = self.arrival;
        self.arrival = Arrival { pressed, fetching, ..Arrival::default() };
        self.scroll.to = None;
        self.overlay = None;
        self.form.sent.clear();
        self.tips.on = None;
    }

    /// Forgets what was only so while the page was open that is left now.
    fn leave_page(&mut self) {
        self.page = Page::default();
        self.long = Long::default();
        self.look = Look::default();
        // The rest is about the window, or about what has just happened in it.
        self.hand = Hand { dropped: self.hand.dropped, ..Hand::default() };
        self.charts = Charts::default();
        self.still.stirred.set(None);
        self.still = Still {
            rows: self.still.rows.take(),
            pointer_at: self.still.pointer_at,
            stirred: self.still.stirred.clone(),
            ..Still::default()
        };
        self.form.fields.clear();
        self.focus.key = None;
        self.scroll.gliding = None;
    }
}

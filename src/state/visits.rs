//! Which page is open, how one gets there, and where it was left.

use std::collections::BTreeMap;

use rune::TextEdit;

use super::toasts::Toast;
use super::{AppState, Overlay};
use crate::hub::Hub;
use crate::metrics::Metric;
use crate::pages::{self, Found};
use crate::ui::kit::safe;

/// How many pages the way back remembers.
const VISITS: usize = 50;

/// Where the focus goes on a page that was opened from another, or from a search.
#[derive(Clone, PartialEq, Debug)]
pub enum Landing {
    /// Before all that is on the page, for Tab to go on from.
    Start,
    /// To the element with this key, once these have been read.
    At(String, Vec<Metric>),
}

impl Landing {
    pub fn on(found: &Found) -> Landing {
        found.place().map_or(Landing::Start, |place| Landing::At(safe(&place), found.metrics()))
    }
}

/// What a page that is still being read was scrolled to.
#[derive(Clone, PartialEq, Debug)]
pub struct Followed {
    pub key: String,
    /// How many readings were still to come then.
    pub waiting: usize,
    /// Where that led, once it is drawn.
    pub landed: Option<f32>,
}

/// Something new that a list of the page is about to have.
#[derive(Clone, PartialEq, Debug)]
pub struct Added {
    /// The key of the list.
    pub list: String,
    pub name: String,
    /// The key of its row, where that is known: several may have the same name.
    pub key: Option<String>,
    /// The keys of the rows that were there before, where neither its key nor its name is known.
    pub had: Option<Vec<String>>,
    /// What adds it, by the key of its progress.
    pub by: String,
    /// It doesn't replace one of the same name.
    pub new: bool,
    /// Until when to look for it, on Rune's clock. The next frame sets that.
    pub until: Option<f64>,
}

/// The key of what scrolls on a page.
pub fn page_key(hub: Hub) -> String {
    format!("page-scroll-{}", hub.slug())
}

/// What Atmos is started for.
#[derive(Clone, PartialEq, Debug)]
pub enum Call {
    Page(Hub),
    /// The search, with these words in it.
    Search(String),
}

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

/// What has the focus without a key that Rune would show it for.
#[derive(Clone, PartialEq, Debug)]
pub enum Ringed {
    /// The control with this key.
    Control(String),
    /// The first control of the row with this key, which came only after Return was let go. It is known
    /// once the row was drawn, for which so many frames are left.
    In(String, u8),
}

/// What the open page was opened for, until the focus is there.
#[derive(Default)]
pub struct Arrival {
    /// The setting that search opened the page for, by key. It is marked.
    pub sought: Option<String>,
    /// The key of a change whose row is to be found in a list of this page, once they are read.
    pub seeking: Option<String>,
    /// What a dialog of this page has just added.
    pub added: Option<Added>,
    /// What is said of that to whoever can't see its row being marked.
    pub told: String,
    /// Where the focus of what opened the page goes.
    pub landing: Option<Landing>,
    /// Return has just opened something from a search, and is still held.
    pub pressed: bool,
    /// It was let go before that had been read.
    pub hasty: bool,
    /// The row that has just got the focus this way, and until when Return presses nothing in it, on Rune's
    /// clock. The next frame sets that. Pressed twice for the search, it would restart a service.
    pub landed: Option<(String, Option<f64>)>,
    /// What this led to. It shows its focus ring until the focus goes on.
    pub ringed: Option<Ringed>,
    pub followed: Option<Followed>,
    /// Whether the focus is on its way from wherever it was to the page that was asked for.
    pub fetching: bool,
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
    pub fn follow_call(&mut self) -> bool {
        if matches!(self.overlay, Some(Overlay::Dialog(_))) {
            return false;
        }
        let Some(call) = self.called.take() else { return false };
        self.clear_search();
        (self.menu.editing, self.menu.context, self.overlay) = (None, None, None);
        match call {
            Call::Page(hub) if hub == self.active_hub => {}
            Call::Page(hub) => {
                self.open(hub);
                self.arrival.landing = Some(Landing::Start);
                self.arrival.fetching = true;
            }
            Call::Search(words) => self.look_for(&words),
        }
        true
    }

    /// Opens what the element `by` on the page leads to. The focus goes along, and back to it.
    pub fn lead(&mut self, found: &Found, by: &str) {
        let left = self.active_hub;
        self.go(found);
        if let Some(visit) = self.trail.behind.last_mut().filter(|visit| left != found.hub && visit.hub == left) {
            visit.by = Some(by.into());
        }
        self.arrival.landing = Some(Landing::on(found));
    }

    /// `open` for the next page or the one before, on the way to another.
    pub fn walk(&mut self, hub: Hub) {
        self.open(hub);
        self.trail.walking = true;
        // It goes on to one beside it.
        let at = Hub::ALL.iter().position(|&h| h == hub).unwrap_or(0);
        self.near =
            [at.checked_sub(1), Some(at + 1)].into_iter().flatten().filter_map(|i| Hub::ALL.get(i).copied()).collect();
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
        self.arrival.landing = Some(visit.by.map_or(Landing::Start, |by| Landing::At(by, pages::metrics(visit.hub))));
    }

    fn show(&mut self, hub: Hub) {
        self.scroll.resume = None;
        if self.active_hub != hub {
            self.settle_nudge();
            let under_way: Vec<_> = self.metrics.busy().map(str::to_string).collect();
            for key in under_way {
                self.toasts.left.entry(key).or_insert(self.active_hub);
            }
            // The page tells by itself how these go.
            self.toasts.left.retain(|_, of| *of != hub);
            let (here, toasts) =
                std::mem::take(&mut self.toasts.all).into_iter().partition::<Vec<_>, _>(|t| t.hub == hub);
            self.toasts.all = toasts;
            self.active_hub = hub;
            self.metrics.tidy(|key| here.iter().any(|toast| toast.key == key));
            self.know();
            self.form.fields.clear();
            self.long.shown.clear();
            self.long.in_view.clear();
            self.long.looked_at.take();
            self.focus.key = None;
            self.long.built.clear();
            self.made.take();
            (self.still.over, self.still.reached) = (None, None);
            (self.still.over_row, self.still.above) = (None, None);
            self.still.steady.clear();
            self.still.looks = (0, 0);
            self.still.stirred.set(None);
            self.look.first_theme = None;
            self.look.dark_themes = None;
            self.look.used_wallpapers.clear();
            self.listed.clear();
            self.told_star = false;
            self.hand.moved_favorite = None;
            self.hand.moved_app = None;
            self.hand.carried = None;
            self.measured.clear();
            self.scroll.gliding = None;
            self.charts.hovered = None;
            self.charts.by_keys = false;
            self.charts.last = None;
            self.hand.drag = None;
            self.hand.held = None;
            self.hand.arranged = None;
            // What was read before is there as the page opens. With the next poll, it would first be drawn
            // with placeholders.
            self.metrics.watch(&self.followed_metrics());
            self.metrics.open_charts(&pages::charts(hub, self.views.span));
        }
        self.arrival.sought = None;
        self.scroll.to = None;
        self.arrival.seeking = None;
        self.arrival.added = None;
        self.arrival.told.clear();
        self.arrival.followed = None;
        self.arrival.landing = None;
        self.arrival.ringed = None;
        self.arrival.hasty = false;
        self.arrival.landed = None;
        self.overlay = None;
        self.form.sent.clear();
        self.tips.on = None;
    }

    /// Opens the page a toast is about, at what it is about.
    pub fn follow(&mut self, toast: &Toast) {
        self.open(toast.hub);
        self.toasts.all.retain(|other| other.key != toast.key);
        if let Some((_, row)) = pages::place_of(toast.hub, &toast.key) {
            self.arrival.landing = Some(Landing::At(safe(&row), pages::metrics(toast.hub)));
            self.scroll.to = Some(safe(&row));
            self.arrival.sought = Some(row);
        } else {
            // The focus waits until the row is known.
            self.arrival.landing = Some(Landing::At("sought".into(), Vec::new()));
            self.arrival.seeking = Some(toast.key.clone());
        }
    }

    /// Remembers the wallpaper in use while its page is open.
    pub fn note_wallpaper(&mut self) {
        if self.active_hub != Hub::Appearance {
            return;
        }
        let Some(now) = self.metrics.text(Metric::AppearanceWallpaper) else { return };
        if !self.look.used_wallpapers.iter().any(|used| used == now) {
            let now = now.to_string();
            self.look.used_wallpapers.insert(0, now);
            self.look.used_wallpapers.truncate(pages::WALLPAPERS);
        }
    }
}

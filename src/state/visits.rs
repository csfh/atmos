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

impl AppState {
    pub fn open(&mut self, hub: Hub) {
        if self.active_hub != hub {
            if !self.walking {
                self.behind.push(self.visit());
                let extra = self.behind.len().saturating_sub(VISITS);
                self.behind.drain(..extra);
            }
            self.ahead.clear();
        }
        self.walking = false;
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
        (self.editing, self.context, self.overlay) = (None, None, None);
        match call {
            Call::Page(hub) if hub == self.active_hub => {}
            Call::Page(hub) => {
                self.open(hub);
                self.landing = Some(Landing::Start);
                self.fetching = true;
            }
            Call::Search(words) => self.look_for(&words),
        }
        true
    }

    /// Opens what the element `by` on the page leads to. The focus goes along, and back to it.
    pub fn lead(&mut self, found: &Found, by: &str) {
        let left = self.active_hub;
        self.go(found);
        if let Some(visit) = self.behind.last_mut().filter(|visit| left != found.hub && visit.hub == left) {
            visit.by = Some(by.into());
        }
        self.landing = Some(Landing::on(found));
    }

    /// `open` for the next page or the one before, on the way to another.
    pub fn walk(&mut self, hub: Hub) {
        self.open(hub);
        self.walking = true;
        // It goes on to one beside it.
        let at = Hub::ALL.iter().position(|&h| h == hub).unwrap_or(0);
        self.near =
            [at.checked_sub(1), Some(at + 1)].into_iter().flatten().filter_map(|i| Hub::ALL.get(i).copied()).collect();
    }

    fn visit(&self) -> Visit {
        // Of what is typed only the searches of its lists, never what a dialog asks for.
        let searches = self.fields.iter().filter(|(key, edit)| key.starts_with("list ") && !edit.text.is_empty());
        let searches = searches.map(|(key, edit)| (key.clone(), edit.text.clone())).collect();
        Visit { hub: self.active_hub, scrolled: self.scrolled.get()[0], shown: self.shown.clone(), searches, by: None }
    }

    /// Goes to the page that was left last, as it was, or on again to the one that this left.
    pub fn go_back(&mut self, on: bool) {
        let here = self.visit();
        let (from, to) = if on { (&mut self.ahead, &mut self.behind) } else { (&mut self.behind, &mut self.ahead) };
        let Some(visit) = from.pop() else { return };
        to.push(here);
        self.walking = false;
        self.show(visit.hub);
        self.shown = visit.shown;
        self.fields.extend(visit.searches.into_iter().map(|(list, text)| (list, TextEdit::new(&text))));
        self.resume = Some(visit.scrolled);
        self.landing = Some(visit.by.map_or(Landing::Start, |by| Landing::At(by, pages::metrics(visit.hub))));
    }

    fn show(&mut self, hub: Hub) {
        self.resume = None;
        if self.active_hub != hub {
            self.settle_nudge();
            let under_way: Vec<_> = self.metrics.busy().map(str::to_string).collect();
            for key in under_way {
                self.left.entry(key).or_insert(self.active_hub);
            }
            // The page tells by itself how these go.
            self.left.retain(|_, of| *of != hub);
            let (here, toasts) = std::mem::take(&mut self.toasts).into_iter().partition::<Vec<_>, _>(|t| t.hub == hub);
            self.toasts = toasts;
            self.active_hub = hub;
            self.metrics.tidy(|key| here.iter().any(|toast| toast.key == key));
            self.know();
            self.fields.clear();
            self.shown.clear();
            self.in_view.clear();
            self.looked_at.take();
            self.focused = None;
            self.built.clear();
            self.made.take();
            (self.over, self.reached) = (None, None);
            (self.over_row, self.above) = (None, None);
            self.steady.clear();
            self.looks = (0, 0);
            self.stirred.set(None);
            self.first_theme = None;
            self.dark_themes = None;
            self.used_wallpapers.clear();
            self.listed.clear();
            self.told_star = false;
            self.moved_favorite = None;
            self.moved_app = None;
            self.carried = None;
            self.measured.clear();
            self.gliding = None;
            self.hovered = None;
            self.by_keys = false;
            self.charted = None;
            self.drag = None;
            self.held = None;
            self.arranged = None;
            // What was read before is there as the page opens. With the next poll, it would first be drawn
            // with placeholders.
            self.metrics.watch(&self.followed_metrics());
            self.metrics.open_charts(&pages::charts(hub, self.span));
        }
        self.sought = None;
        self.scroll_to = None;
        self.seeking = None;
        self.added = None;
        self.told_added.clear();
        self.followed = None;
        self.landing = None;
        self.ringed = None;
        self.hasty = false;
        self.landed = None;
        self.overlay = None;
        self.sent.clear();
        self.tip = None;
    }

    /// Opens the page a toast is about, at what it is about.
    pub fn follow(&mut self, toast: &Toast) {
        self.open(toast.hub);
        self.toasts.retain(|other| other.key != toast.key);
        if let Some((_, row)) = pages::place_of(toast.hub, &toast.key) {
            self.landing = Some(Landing::At(safe(&row), pages::metrics(toast.hub)));
            self.scroll_to = Some(safe(&row));
            self.sought = Some(row);
        } else {
            // The focus waits until the row is known.
            self.landing = Some(Landing::At("sought".into(), Vec::new()));
            self.seeking = Some(toast.key.clone());
        }
    }

    /// Folds the sidebar to icons, or opens it again, and says whether it did. In a narrow window it is always
    /// folded.
    pub fn fold_sidebar(&mut self, repeated: bool) -> bool {
        let can = self.roomy.get();
        if can && !repeated {
            self.tip = None;
            self.prefs.fold();
        }
        can
    }

    /// Remembers the wallpaper in use while its page is open.
    pub fn note_wallpaper(&mut self) {
        if self.active_hub != Hub::Appearance {
            return;
        }
        let Some(now) = self.metrics.text(Metric::AppearanceWallpaper) else { return };
        if !self.used_wallpapers.iter().any(|used| used == now) {
            let now = now.to_string();
            self.used_wallpapers.insert(0, now);
            self.used_wallpapers.truncate(pages::WALLPAPERS);
        }
    }
}

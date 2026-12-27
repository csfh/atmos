//! What a page was opened for: the setting or the row that a search, a link or a notification leads to, and what was
//! just added to a list.

use atmos_protocol::view::{Kind, Place};
use rune::TextEdit;

use super::lists::is_searched;
use super::{AppState, row_key, safe, section_key, setting_key};

/// Where the focus goes on a page that was opened from another, or from a search.
#[derive(Clone, PartialEq, Debug)]
pub enum Landing {
    /// Before all that is on the page, for Tab to go on from.
    Start,
    /// To what the page was opened for, once that is there.
    Sought,
    /// To the element with this key, once the page has been read.
    At(String),
}

/// What a page that is still being read was scrolled to.
#[derive(Clone, PartialEq, Debug)]
pub struct Followed {
    pub key: String,
    /// How much was still to come then.
    pub waiting: usize,
    /// Where that led, once it is drawn.
    pub landed: Option<f32>,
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
    /// What is to be found on it.
    pub place: Option<Place>,
    /// The key of the setting or the row that was found. It is marked.
    pub sought: Option<String>,
    /// The key of a new row, to scroll to it.
    pub added: Option<String>,
    /// What is said of a new row to whoever can't see it being marked.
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

impl Arrival {
    pub fn seeks(&self, key: &str) -> bool {
        self.sought.as_deref() == Some(key)
    }
}

impl AppState {
    /// Goes to a place on the open page as soon as it is there, with the focus.
    pub fn arrive_at(&mut self, place: Place) {
        self.arrival.landing = Some(if place.key.is_empty() { Landing::Start } else { Landing::Sought });
        self.arrival.place = Some(place).filter(|place| !place.key.is_empty());
        self.arrive();
    }

    /// Looks for what the page was opened for, if it isn't found yet. Says whether that is over.
    pub fn arrive(&mut self) -> bool {
        let Some(place) = self.arrival.place.take() else { return false };
        let Some(page) = self.feed.page() else {
            self.arrival.place = Some(place);
            return false;
        };
        // A list without what is looked for may get it with the next reading.
        let within = !place.entry.is_empty() || !place.setting.is_empty();
        let there = page.at(&place).filter(|spot| !within || !spot.item.reading);
        let Some((item, row)) = there.map(|spot| (spot.item.clone(), spot.row.cloned())) else {
            if page.waiting() > 0 {
                self.arrival.place = Some(place);
                return false;
            }
            self.arrival.landing = self.arrival.landing.take().map(|_| Landing::Start);
            return true;
        };
        // A list that has no search is found by its title.
        let titled = item.kind == Kind::List && row.is_none() && !is_searched(&item);
        let section = page.sections.iter().find(|section| section.items.iter().any(|one| one.key == item.key));
        let title = section.filter(|_| titled).map(|section| section_key(&section.title));
        if item.kind == Kind::List {
            // A row of a list that has a search is searched for.
            let find =
                if place.find.is_empty() { row.as_ref().map_or("", |row| row.title.trim()) } else { &place.find };
            self.uncover(&item.key, if is_searched(&item) { find } else { "" });
        }
        if row.is_some() {
            self.show_all(&item.key);
        }
        if item.kind == Kind::Drawing {
            self.look.dark_themes = None;
            self.show_all(&item.key);
        }
        let key = match row {
            Some(row) if !place.setting.is_empty() => setting_key(&item.key, &row, &place.setting),
            Some(row) => row_key(&item.key, &row),
            None if !place.entry.is_empty() => place.entry,
            None => item.key.clone(),
        };
        self.scroll.to = Some(title.unwrap_or_else(|| safe(&key)));
        self.arrival.sought = Some(key);
        true
    }

    /// Marks what was just added to a list of the open page, and scrolls to it. The focus stays, for whoever adds
    /// another. `heard` says it to who can't see that.
    pub(super) fn show_added(&mut self, added: &Place, heard: &str) {
        let Some(page) = self.feed.page().filter(|_| added.page == self.active_hub.slug()) else { return };
        let Some(item) = page.item(&added.key).cloned() else { return };
        let Some(at) = self.steadied(&item).iter().position(|row| row.key == added.entry) else { return };
        let row = format!("{} {}", added.key, added.entry);
        self.arrival.told = heard.into();
        self.page.told_star = false;
        // What is searched for there might hide it, and so might the button for more.
        self.uncover(&item.key, "");
        self.show_all(&item.key);
        // Of a very long list only the rows near the window are built, and there is no scrolling to others.
        self.long.built.insert(item.key.clone(), at.saturating_sub(5)..at + 6);
        self.arrival.added = Some(safe(&row));
        self.arrival.sought = Some(row);
    }

    /// Has a list of the open page show what is found for this, and nothing else that was typed for it.
    fn uncover(&mut self, list: &str, find: &str) {
        let along = self.feed.page().and_then(|page| page.item(list)?.list.as_ref()).map(|list| list.along.clone());
        for list in along.iter().map(String::as_str).chain([list]).filter(|list| !list.is_empty()) {
            self.form.fields.remove(list);
        }
        if !find.is_empty() {
            *self.field(list) = TextEdit::new(find);
        }
    }

    /// Has a list or a gallery of the open page show all that it has.
    fn show_all(&mut self, of: &str) {
        self.long.shown.insert(of.into(), usize::MAX);
    }
}

//! A page as atmosd has told it.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::rc::Rc;

use super::Drawn;
use atmos_metrics::view::{self, Entry, Kind, Outline, Place, Update};

#[derive(Default)]
pub struct Page {
    pub sections: Vec<Section>,
    /// Whether it is as it was when it was left, or before atmosd was gone.
    dated: bool,
    /// The keys of lists that atmosd left out once it had read them.
    left_out: BTreeSet<String>,
}

/// A titled block of a page.
pub struct Section {
    pub title: String,
    pub items: Vec<Rc<Item>>,
}

/// An item of a page, or a row of one that is a list.
#[derive(Clone, Copy)]
pub struct Spot<'a> {
    pub item: &'a Rc<Item>,
    pub row: Option<&'a Entry>,
}

impl Spot<'_> {
    pub fn name(&self) -> String {
        self.row.map_or_else(|| self.item.label.clone(), Entry::name)
    }

    pub fn place(&self) -> Place {
        let entry = self.row.map(|row| row.key.clone()).unwrap_or_default();
        Place { key: self.item.key.clone(), entry, ..Place::default() }
    }
}

/// What a key is about: `bluetooth.connect` and `bluetooth.disconnect` of a headset are both about that.
pub(super) fn thing(key: &str) -> Option<(&str, &str)> {
    let (action, thing) = key.split_once(' ')?;
    Some((action.split('.').next()?, thing))
}

/// An item of a page, and what its drawing shows.
#[derive(Default)]
pub struct Item {
    view: view::Item,
    pub drawn: Drawn,
}

impl Deref for Item {
    type Target = view::Item;

    fn deref(&self) -> &view::Item {
        &self.view
    }
}

impl From<view::Item> for Item {
    fn from(mut view: view::Item) -> Item {
        let drawn = Drawn::read(&view.drawing, std::mem::take(&mut view.of));
        Item { view, drawn }
    }
}

impl Page {
    /// All of its items, in their order.
    pub fn items(&self) -> impl Iterator<Item = &Rc<Item>> {
        self.sections.iter().flat_map(|section| &section.items)
    }

    /// The item with this key.
    pub fn item(&self, key: &str) -> Option<&Rc<Item>> {
        self.items().find(|item| item.key == key)
    }

    /// The item or the row that says how something with this key goes.
    pub fn telling(&self, key: &str) -> Option<Spot<'_>> {
        self.spot(|own| own == key)
    }

    /// Where a place on it is. A row may be gone, or have other buttons now: then it is any that does something with
    /// the same thing.
    pub fn at(&self, place: &Place) -> Option<Spot<'_>> {
        let item = self.item(&place.key);
        let is_it = |row: &&Entry| match &*place.entry {
            "" => row.has_setting(&place.setting),
            entry => row.key == entry,
        };
        let row = || item.and_then(|item| item.rows.iter().find(is_it));
        if let Some(item) = item {
            // What is drawn has no rows, but places of its own.
            let there = place.entry.is_empty() || item.kind == Kind::Drawing || row().is_some();
            return there.then(|| Spot { item, row: row() });
        }
        self.telling(&place.key).or_else(|| {
            let of = thing(&place.key)?;
            self.spot(|own| thing(own) == Some(of))
        })
    }

    fn spot(&self, tells: impl Fn(&str) -> bool) -> Option<Spot<'_>> {
        self.items().find_map(|item| {
            if item.keys().into_iter().chain(item.drawn.keys()).any(&tells) {
                return Some(Spot { item, row: None });
            }
            item.rows.iter().find(|row| row.keys().into_iter().any(&tells)).map(|row| Spot { item, row: Some(row) })
        })
    }

    /// How much of it is still being read.
    pub fn waiting(&self) -> usize {
        self.items().filter(|item| item.reading).count() + usize::from(self.dated)
    }

    /// The keys of the lists that aren't there after all.
    pub fn left_out(&self) -> impl Iterator<Item = &str> {
        self.left_out.iter().map(String::as_str)
    }

    /// Notes that nothing more is told of it.
    pub(super) fn leave(&mut self) {
        self.dated = true;
    }

    /// Takes in what is new, and says whether any of it had been waited for.
    pub(super) fn take_in(&mut self, update: Update) -> bool {
        // An atmosd that was started again first says of everything that it is still reading it. What was there says
        // more than that.
        let all_anew = std::mem::take(&mut self.dated);
        let mut had: BTreeMap<String, Rc<Item>> = self.items().map(|item| (item.key.clone(), item.clone())).collect();
        let mut awaited = all_anew;
        for item in update.items {
            let before = had.get(&item.key);
            if all_anew && item.reading && before.is_some_and(|before| !before.reading) {
                continue;
            }
            awaited |= before.is_none_or(|before| before.reading) && !item.reading;
            had.insert(item.key.clone(), Rc::new(item.into()));
        }
        let outline = if update.sections.is_empty() { self.outline() } else { update.sections };
        let section = |Outline { title, keys }: Outline| {
            let items = keys.iter().filter_map(|key| had.get(key).cloned()).collect();
            Section { title, items }
        };
        self.sections = outline.into_iter().map(section).collect();
        let there: BTreeSet<&str> = self.items().map(|item| item.key.as_str()).collect();
        let gone = had.values().filter(|item| item.list.is_some() && !there.contains(item.key.as_str()));
        self.left_out = gone.map(|item| item.key.clone()).collect();
        awaited
    }

    fn outline(&self) -> Vec<Outline> {
        let keys = |section: &Section| section.items.iter().map(|item| item.key.clone()).collect();
        self.sections.iter().map(|section| Outline { title: section.title.clone(), keys: keys(section) }).collect()
    }
}

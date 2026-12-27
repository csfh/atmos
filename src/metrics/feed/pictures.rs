//! The pictures on the open page, which atmosd reads from their files: icons of apps, wallpapers in small, and
//! that of the account.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rune::{Image, ImageCache, Waker};

use super::Feed;
use crate::hub::Hub;
use crate::metrics::link::Fetched;

/// What there is of a picture.
pub enum Picture {
    /// It is there in a moment.
    Coming,
    /// There is none, or none that can be shown.
    Missing,
    There(Image),
}

pub(super) struct Pictures {
    /// Called when there is something to ask for, or to draw.
    pub(super) wake: Waker,
    cache: Option<ImageCache>,
    page: Option<Hub>,
    shown: BTreeMap<String, Held>,
    /// The files to ask for, and those that atmosd is asked for now. That is one question at a time.
    wanted: BTreeSet<String>,
    asked: BTreeSet<String>,
}

#[derive(Default)]
struct Held {
    /// That of its file, which often comes anew under the same name. It is empty while there is none.
    version: String,
    /// None is for one that is missing.
    image: Option<Image>,
    answered: bool,
    /// Whether it was drawn since its file may have changed.
    current: bool,
    /// Whether the page is still to be drawn with it.
    awaited: bool,
}

impl Default for Pictures {
    fn default() -> Pictures {
        Pictures {
            wake: Arc::new(|| ()),
            cache: None,
            page: None,
            shown: BTreeMap::new(),
            wanted: BTreeSet::new(),
            asked: BTreeSet::new(),
        }
    }
}

impl Pictures {
    fn of(&mut self, file: &str) -> Picture {
        if !self.shown.contains_key(file) {
            self.shown.insert(file.into(), Held::default());
        }
        let held = self.shown.get_mut(file).expect("it was put in");
        if !std::mem::replace(&mut held.current, true) {
            self.wanted.insert(file.into());
            (self.wake)();
        }
        match &held.image {
            None if !held.answered => Picture::Coming,
            Some(image) if !image.is_ready() => Picture::Coming,
            Some(image) if image.error().is_none() => Picture::There(image.clone()),
            _ => Picture::Missing,
        }
    }

    /// Lets go of those of another page. In memory a photo is many times its file.
    fn turn_to(&mut self, page: Hub) {
        if self.page.replace(page) != Some(page) {
            self.shown.clear();
            self.wanted.clear();
        }
    }

    /// The files to ask for now, with the version that is here of each.
    fn ask(&mut self) -> Option<BTreeMap<String, String>> {
        if !self.asked.is_empty() || self.wanted.is_empty() {
            return None;
        }
        self.asked = std::mem::take(&mut self.wanted);
        let version = |file: &String| self.shown.get(file).map(|held| held.version.clone()).unwrap_or_default();
        Some(self.asked.iter().map(|file| (file.clone(), version(file))).collect())
    }

    /// Nobody answers any more, so all that was asked for is asked for again.
    pub(super) fn unanswered(&mut self) {
        self.wanted.append(&mut self.asked);
    }

    /// Takes in an answer, and says whether that changes what is drawn already. A picture is made ready in the
    /// background. What there was no room for in the answer is asked for again. Without an answer that can be read
    /// there is nothing to show.
    pub(super) fn take_in(&mut self, found: Option<BTreeMap<String, Fetched>>) -> bool {
        let mut gone = false;
        let unreadable = found.is_none();
        let mut found = found.unwrap_or_default();
        for file in std::mem::take(&mut self.asked) {
            let Some(held) = self.shown.get_mut(&file) else { continue };
            let Some(fetched) = found.remove(&file).or_else(|| unreadable.then(Fetched::default)) else {
                self.wanted.insert(file);
                continue;
            };
            let first = !std::mem::replace(&mut held.answered, true);
            held.version = fetched.version;
            if let Some(data) = fetched.data {
                let cache = self.cache.get_or_insert_with(|| ImageCache::new(self.wake.clone()));
                held.image = Some(cache.load(data));
                held.awaited = true;
            } else if held.version.is_empty() {
                gone |= held.image.take().is_some() || first;
            }
        }
        gone
    }

    /// Whether one that is waited for is ready now, or turned out to be none.
    fn arrived(&mut self) -> bool {
        let ready = |held: &&mut Held| held.awaited && held.image.as_ref().is_some_and(Image::is_ready);
        self.shown.values_mut().filter(ready).map(|held| held.awaited = false).count() > 0
    }

    /// Notes that any file may be another one now. Each is asked for again when it is drawn next, and only sent
    /// if it is.
    pub(super) fn outdate(&mut self) {
        self.shown.values_mut().for_each(|held| held.current = false);
    }
}

impl Feed {
    /// The picture in a file that a metric names.
    pub fn picture(&self, file: &str) -> Picture {
        if file.is_empty() { Picture::Missing } else { self.pictures.borrow_mut().of(file) }
    }

    /// Notes which page is drawn.
    pub fn turn_to(&self, page: Hub) {
        self.pictures.borrow_mut().turn_to(page);
    }

    /// Asks for the pictures that were drawn and aren't here, and says whether there are new ones to draw.
    pub fn follow_pictures(&mut self) -> bool {
        let pictures = self.pictures.get_mut();
        if let Some(link) = &self.link
            && let Some(files) = pictures.ask()
            && !link.pictures(&files)
        {
            pictures.unanswered();
        }
        pictures.arrived()
    }

    /// Answers for atmosd what a file has in it, for tests.
    pub fn put_picture(&mut self, file: &str, data: Option<&[u8]>) {
        let pictures = self.pictures.get_mut();
        pictures.shown.entry(file.into()).or_default().current = true;
        pictures.wanted.remove(file);
        pictures.asked = BTreeSet::from([file.to_string()]);
        let version = data.map(|data| format!("{data:x?}")).unwrap_or_default();
        let fetched = Fetched { version, data: data.map(Into::into) };
        self.given |= pictures.take_in(Some(BTreeMap::from([(file.to_string(), fetched)])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc8\xa0\xa0\x00\x00\x02\xa4\x01\x01\xe3L\xa7-\x00\x00\x00\x00IEND\xaeB`\x82";

    fn fetched(all: &[(&str, &str, Option<&[u8]>)]) -> Option<BTreeMap<String, Fetched>> {
        let one = |(file, version, data): &(&str, &str, Option<&[u8]>)| {
            (file.to_string(), Fetched { version: version.to_string(), data: data.map(Into::into) })
        };
        Some(all.iter().map(one).collect())
    }

    fn known(all: &[(&str, &str)]) -> Option<BTreeMap<String, String>> {
        Some(all.iter().map(|(file, version)| (file.to_string(), version.to_string())).collect())
    }

    /// Answers with a picture for /a, and waits until that can be drawn.
    fn with_a(all: &mut Pictures) {
        assert!(!all.take_in(fetched(&[("/a", "1", Some(DOT))])), "it isn't ready yet");
        while !all.arrived() {
            std::thread::yield_now();
        }
        assert!(matches!(all.of("/a"), Picture::There(_)) && !all.arrived());
    }

    #[test]
    fn a_picture_is_fetched_once() {
        let mut all = Pictures::default();
        assert!(matches!(all.of("/a"), Picture::Coming) && matches!(all.of("/b"), Picture::Coming));
        assert_eq!(all.ask(), known(&[("/a", ""), ("/b", "")]));
        assert!(matches!(all.of("/c"), Picture::Coming));
        assert_eq!(all.ask(), None, "one question at a time");
        // There was no room for the second one.
        with_a(&mut all);
        assert_eq!(all.ask(), known(&[("/b", ""), ("/c", "")]));
        // Without an answer they are asked for once more.
        all.unanswered();
        assert_eq!(all.ask(), known(&[("/b", ""), ("/c", "")]));
        assert!(all.take_in(fetched(&[("/b", "", None), ("/c", "", None)])));
        assert!(matches!(all.of("/b"), Picture::Missing));
        assert_eq!(all.ask(), None);
    }

    /// Asked for again it would be refused again, without an end.
    #[test]
    fn a_picture_that_is_refused_is_missing() {
        let mut all = Pictures::default();
        all.of("/a");
        all.ask();
        assert!(all.take_in(None));
        assert!(matches!(all.of("/a"), Picture::Missing));
        assert_eq!(all.ask(), None);
    }

    #[test]
    fn a_picture_that_may_have_changed_is_asked_for_again() {
        let mut all = Pictures::default();
        all.of("/a");
        all.ask();
        with_a(&mut all);
        all.outdate();
        assert_eq!(all.ask(), None, "nothing of it is drawn");
        assert!(matches!(all.of("/a"), Picture::There(_)));
        assert_eq!(all.ask(), known(&[("/a", "1")]));
        assert!(!all.take_in(fetched(&[("/a", "1", None)])), "it is the same");
        assert!(matches!(all.of("/a"), Picture::There(_)));
        all.outdate();
        all.of("/a");
        all.ask();
        assert!(all.take_in(fetched(&[("/a", "", None)])), "it is gone");
        assert!(matches!(all.of("/a"), Picture::Missing));
    }

    #[test]
    fn a_page_takes_its_pictures_with_it() {
        let mut all = Pictures::default();
        all.turn_to(Hub::Accounts);
        all.of("/a");
        all.ask();
        all.of("/b");
        all.turn_to(Hub::Applications);
        assert!(!all.take_in(fetched(&[("/a", "1", Some(DOT))])));
        assert!(all.shown.is_empty() && all.ask().is_none());
        all.turn_to(Hub::Applications);
        all.of("/c");
        assert_eq!(all.ask(), known(&[("/c", "")]));
    }
}

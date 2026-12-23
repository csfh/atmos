//! Pictures from files: that of the account, and the wallpapers in small.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use rune::{Image, ImageCache, Waker};

use crate::hub::Hub;

/// More than any picture of an account. atmosd refuses larger ones too.
const LARGEST: u64 = 5 * 1024 * 1024;

/// Holds the pictures that the open page shows.
pub struct Pictures {
    /// Called when one is ready to be drawn.
    pub wake: Waker,
    cache: Option<ImageCache>,
    page: Option<Hub>,
    shown: BTreeMap<PathBuf, Picture>,
}

struct Picture {
    /// The time and size of its file. Another one mostly comes under the same name.
    file: (Option<SystemTime>, u64),
    image: Image,
    /// It was drawn before it was ready.
    awaited: bool,
}

impl Default for Pictures {
    fn default() -> Pictures {
        Pictures { wake: Arc::new(|| ()), cache: None, page: None, shown: BTreeMap::new() }
    }
}

impl Pictures {
    /// The picture in a file, unless it is known that it can't be shown. It is made ready in the
    /// background, and draws nothing until then.
    pub fn of(&mut self, path: &Path) -> Option<Image> {
        let about = std::fs::metadata(path).ok().filter(|about| about.is_file() && about.len() <= LARGEST)?;
        let file = (about.modified().ok(), about.len());
        if self.shown.get(path).is_none_or(|picture| picture.file != file) {
            let cache = self.cache.get_or_insert_with(|| ImageCache::new(self.wake.clone()));
            // By what is in it: by its name it would stay the old one.
            let image = cache.load(std::fs::read(path).ok()?);
            self.shown.insert(path.into(), Picture { file, image, awaited: false });
        }
        let picture = self.shown.get_mut(path)?;
        picture.awaited = !picture.image.is_ready();
        picture.image.error().is_none().then(|| picture.image.clone())
    }

    /// Whether one that is waited for is ready now, or turned out to be none.
    pub fn arrived(&mut self) -> bool {
        let mut arrived = false;
        for picture in self.shown.values_mut().filter(|picture| picture.awaited && picture.image.is_ready()) {
            picture.awaited = false;
            arrived = true;
        }
        arrived
    }

    /// Lets go of those of another page. In memory a photo is many times its file.
    pub fn turn_to(&mut self, page: Hub) {
        if self.page.replace(page) != Some(page) {
            self.shown.clear();
        }
    }
}

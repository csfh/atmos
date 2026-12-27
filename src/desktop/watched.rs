//! A file that is read again once it has changed.

use std::path::PathBuf;
use std::time::SystemTime;

/// What tells one state of a file from another. None is for one that isn't there.
type Stamp = Option<(SystemTime, u64)>;

pub(super) struct Watched {
    file: PathBuf,
    /// As it was last, if it was ever looked at.
    last: Option<Stamp>,
}

impl Watched {
    pub(super) fn new(file: PathBuf) -> Watched {
        Watched { file, last: None }
    }

    /// Whether it is another way than the last time, or this is the first.
    pub(super) fn changed(&mut self) -> bool {
        let now = std::fs::metadata(&self.file).ok().and_then(|of| Some((of.modified().ok()?, of.len())));
        self.last.replace(now) != Some(now)
    }

    /// What is in it, which is nothing if it isn't there.
    pub(super) fn text(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap_or_default()
    }
}

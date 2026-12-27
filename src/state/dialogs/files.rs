//! Choosing files and folders, with the desktop's own dialog or by typing a path.

use atmos_protocol::view::{Call, File};

use crate::feed::Chosen;
use crate::state::AppState;

impl AppState {
    /// Asks for a file or a folder with the desktop's own dialog, then does this with it.
    pub fn with_file(&mut self, file: &File, does: &Call) {
        if self.form.choosing.is_none() {
            self.feed.choose(file);
            self.form.choosing = Some((file.clone(), does.clone()));
        }
    }

    /// Goes on once the dialog for a file or a folder is over. Says whether anything changed.
    pub fn settle_file(&mut self) -> bool {
        let Some(chosen) = self.feed.file() else { return false };
        let Some((file, does)) = self.form.choosing.take() else { return false };
        match chosen {
            Chosen::Nothing => return false,
            // The same folder again.
            Chosen::Path(path) if path == file.from => {}
            Chosen::Path(path) => self.run(&does.with(&file.into, path.into())),
            // There is no such dialog, so the path is typed.
            Chosen::Typed(asks) => self.ask(&asks, &does),
            Chosen::Failed(why) => self.feed.fail(&does.key, why),
        }
        true
    }
}

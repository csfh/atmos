//! What follows once something that was asked for is over: a dialog closes, something is asked next, a new row is
//! shown, or a notification tells of it.

use crate::feed::Work;
use crate::state::AppState;

impl AppState {
    /// Goes on with all that is over. Says whether there was anything.
    pub fn finish(&mut self) -> bool {
        let all = self.feed.finished();
        for over in &all {
            if self.settle_dialog(over) || self.tell_starred(over) {
                continue;
            }
            if let Work::Done(outcome) = &over.work {
                if let Some(next) = &outcome.next {
                    // The path of a file may have been typed. The keyboard would stay in that field.
                    self.dismiss();
                    self.feed.forget(&over.call.key);
                    self.press_for(next);
                    continue;
                }
                if let Some(added) = outcome.added.as_ref().filter(|_| self.overlay.is_none()) {
                    self.show_added(added, &outcome.heard);
                }
            }
            self.tell_of(over);
        }
        !all.is_empty()
    }
}

//! What becomes of a dialog once atmosd has answered.

use super::{Overlay, Step};
use crate::feed::{Finished, Work};
use crate::state::AppState;

impl AppState {
    /// Closes the open dialog if this is what it asked for, or has it say why that isn't done. Says whether it was.
    pub fn settle_dialog(&mut self, over: &Finished) -> bool {
        if !matches!(&self.overlay, Some(Overlay::Dialog(dialog)) if dialog.awaits(&over.call.key)) {
            return false;
        }
        match &over.work {
            Work::Failed(why, about) => {
                // Its row on the page would say so as well.
                self.feed.forget(&over.call.key);
                self.refuse(why.clone(), about.as_deref());
                true
            }
            _ => {
                self.dismiss();
                // What it says of it is for its row, or for a notification.
                false
            }
        }
    }

    /// Has a dialog be as before if what it asked for was called off, as at the prompt for the password. What was
    /// typed can be sent again. Says whether it was.
    pub fn settle_called_off(&mut self) -> bool {
        let Some(Overlay::Dialog(dialog)) = &mut self.overlay else { return false };
        let Step::Sent(key) = &dialog.step else { return false };
        let off = self.feed.work(key).is_none();
        if off {
            dialog.step = Step::Asking;
            self.form.sent.clear();
        }
        off
    }
}

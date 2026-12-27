//! What can be done with atmosd.

use rune::Tx;

use crate::state::AppState;

impl AppState {
    /// Has the service start again, once it has saved its history.
    pub fn restart_service(&mut self) {
        self.overlay = None;
        self.feed.restart();
    }

    /// Closes this window, and has Atmos started anew on its page: the version that was installed since, and with a
    /// service, which is started along with it.
    pub fn reopen(&mut self, tx: &mut Tx) {
        self.anew = Some(self.active_hub);
        tx.close_window();
    }

    /// Opens what the service said lately in a terminal.
    pub fn show_service_log(&mut self) {
        self.overlay = None;
        let log = self.feed.frame().service.log.clone();
        self.press_for(&log);
    }
}

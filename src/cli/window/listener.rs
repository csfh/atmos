//! Hearing what the open window is asked for.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;

use super::Asked;
use super::single::{PATIENCE, take_place};
use crate::cli::Atmosd;
use atmos_protocol::wire;

/// How long until an atmosd that is gone is looked for again.
const AGAIN: Duration = Duration::from_secs(2);

/// What the open window hears atmosd with when it is asked for.
pub struct Listener {
    pub(super) socket: PathBuf,
    pub(super) own: String,
    pub(super) atmosd: Option<Atmosd>,
}

impl Listener {
    /// Hands on what it is asked for, with what says that it was done.
    pub fn serve(mut self, does: impl Fn(Asked, Box<dyn FnOnce() + Send>) + Send + 'static) {
        std::thread::spawn(move || {
            loop {
                if let Some(atmosd) = &mut self.atmosd {
                    hear(atmosd, &does);
                }
                std::thread::sleep(AGAIN);
                self.atmosd = Atmosd::at(&self.socket, PATIENCE);
                if let Some(atmosd) = &mut self.atmosd {
                    take_place(atmosd, &self.own, None);
                }
            }
        });
    }
}

/// Listens until atmosd ends or hangs, which otherwise says every few seconds that it is well.
fn hear(atmosd: &mut Atmosd, does: &impl Fn(Asked, Box<dyn FnOnce() + Send>)) {
    while let Ok(sent) = atmosd.hear() {
        if sent["event"] != "called" {
            continue;
        }
        let (called, back) = (&sent["result"], atmosd.answers());
        let came = json!({"id": 1, "op": "window.came", "key": called["call"]});
        let done = move || {
            if let Ok(back) = back {
                let _ = wire::write(back, &came);
            }
        };
        does(Asked::read(&called["wanted"]), Box::new(done));
    }
}

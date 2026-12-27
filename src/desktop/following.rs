//! A thread that looks at the desktop, and has the window drawn anew once that looks another way.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use rune::Waker;

use super::Desktop;
use super::looking::Looking;

/// How often it looks.
const AGAIN: Duration = Duration::from_millis(500);

/// Without a window, as in a test, nobody looks.
#[derive(Default)]
pub struct Following(Option<Receiver<Desktop>>);

impl Following {
    pub fn start(waker: Waker) -> Following {
        let (tell, told) = channel();
        let look = move || {
            let Some(mut looking) = Looking::begin() else { return };
            let mut last = None;
            loop {
                let now = looking.again();
                if last.replace(now) != Some(now) {
                    if tell.send(now).is_err() {
                        return;
                    }
                    waker();
                }
                std::thread::sleep(AGAIN);
            }
        };
        let started = std::thread::Builder::new().name("desktop".into()).spawn(look);
        Following(started.is_ok().then_some(told))
    }

    /// How the desktop looks, if that is known within this time.
    pub fn first(&self, patience: Duration) -> Option<Desktop> {
        self.0.as_ref()?.recv_timeout(patience).ok()
    }

    /// How it looks since this was asked last, if that is another way.
    pub fn news(&self) -> Option<Desktop> {
        self.0.as_ref()?.try_iter().last()
    }
}

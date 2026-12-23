//! Wakes the window after a while.
//!
//! Rune's own timers would do, but on Wayland one that comes due while the window can't be seen, as on another
//! workspace, stays due until it is seen again, and keeps a processor busy all that time. This one rings once.

use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use rune::{Tx, Waker};

/// Without a window, as in a test, Rune's timers are used.
#[derive(Default)]
pub struct Alarm {
    set: Option<Sender<Instant>>,
}

impl Alarm {
    pub fn new(waker: Waker) -> Alarm {
        let (set, asked) = channel::<Instant>();
        std::thread::Builder::new()
            .name("alarm".into())
            .spawn(move || {
                let mut next: Option<Instant> = None;
                loop {
                    let rest = next.map(|at| at.saturating_duration_since(Instant::now()));
                    let heard = match rest {
                        Some(rest) => asked.recv_timeout(rest),
                        None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    };
                    match heard {
                        Ok(at) => next = Some(next.map_or(at, |next| next.min(at))),
                        Err(RecvTimeoutError::Timeout) => {
                            next = None;
                            waker();
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .map(|_| Alarm { set: Some(set) })
            .unwrap_or_default()
    }

    /// Has the window look again after this long, or sooner if something else has it.
    pub fn wake_after(&self, tx: &mut Tx, wait: Duration) {
        let sent = self.set.as_ref().is_some_and(|set| set.send(Instant::now() + wait).is_ok());
        if !sent {
            tx.wake_after(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// However often it is set for the same moment, and whether or not anybody looks once it rings.
    #[test]
    fn it_rings_once() {
        let rung = Arc::new(AtomicUsize::new(0));
        let counts = rung.clone();
        let alarm = Alarm::new(Arc::new(move || {
            counts.fetch_add(1, Ordering::SeqCst);
        }));
        let set = alarm.set.as_ref().unwrap();
        let start = Instant::now();
        set.send(start + Duration::from_millis(60)).unwrap();
        set.send(start + Duration::from_secs(60)).unwrap();
        set.send(start + Duration::from_millis(40)).unwrap();
        while rung.load(Ordering::SeqCst) == 0 {
            assert!(start.elapsed() < Duration::from_secs(5), "it never rang");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(start.elapsed() >= Duration::from_millis(40), "too soon");
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(rung.load(Ordering::SeqCst), 1);
    }
}

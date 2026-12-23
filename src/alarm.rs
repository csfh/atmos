//! Wakes the window after a while.
//!
//! Rune's own timers would do, but on Wayland one that comes due while the window can't be seen, as on another
//! workspace, stays due until it is seen again, and keeps a processor busy all that time. This one rings once.

use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rune::{Tx, Waker};

/// Without a window, as in a test, Rune's timers are used.
#[derive(Default)]
pub struct Alarm {
    set: Option<Sender<Instant>>,
    /// When it rings next. It is only told of what comes sooner, as telling it wakes its thread, and it is
    /// set again with every frame that is drawn.
    next: Arc<Mutex<Option<Instant>>>,
}

/// The same moment comes out a little different each time it is worked out.
const SAME: Duration = Duration::from_millis(4);

impl Alarm {
    pub fn new(waker: Waker) -> Alarm {
        let (set, asked) = channel::<Instant>();
        let known = Arc::new(Mutex::new(None));
        let rings = known.clone();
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
                            // Before anybody looks again, who may set it anew.
                            *rings.lock().unwrap_or_else(PoisonError::into_inner) = None;
                            waker();
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .map(|_| Alarm { set: Some(set), next: known })
            .unwrap_or_default()
    }

    /// Has it ring at this time, or sooner if it is set for that. Says whether it will.
    fn ring_at(&self, at: Instant) -> bool {
        let Some(set) = &self.set else { return false };
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        if next.is_some_and(|next| next <= at + SAME) {
            return true;
        }
        *next = Some(at);
        set.send(at).is_ok()
    }

    /// Has the window look again after this long, or sooner if something else has it.
    pub fn wake_after(&self, tx: &mut Tx, wait: Duration) {
        if !self.ring_at(Instant::now() + wait) {
            tx.wake_after(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// However often it is set for the same moment, and whether or not anybody looks once it rings.
    #[test]
    fn it_rings_once() {
        let rung = Arc::new(AtomicUsize::new(0));
        let counts = rung.clone();
        let alarm = Alarm::new(Arc::new(move || {
            counts.fetch_add(1, Ordering::SeqCst);
        }));
        let start = Instant::now();
        let ring_after = |millis| assert!(alarm.ring_at(start + Duration::from_millis(millis)));
        let wait_for = |times| {
            while rung.load(Ordering::SeqCst) < times {
                assert!(start.elapsed() < Duration::from_secs(5), "it never rang");
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        ring_after(60);
        ring_after(60_000);
        ring_after(40);
        wait_for(1);
        assert!(start.elapsed() >= Duration::from_millis(40), "too soon");
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(rung.load(Ordering::SeqCst), 1);
        // What it had is forgotten then, so it can be set for later.
        ring_after(300);
        wait_for(2);
        assert!(start.elapsed() >= Duration::from_millis(300), "too soon");
    }

    /// Every frame sets it, mostly for when it rings anyway.
    #[test]
    fn it_is_only_told_what_is_sooner() {
        let (set, told) = channel();
        let alarm = Alarm { set: Some(set), next: Arc::default() };
        let at = Instant::now() + Duration::from_secs(60);
        for millis in [0, 1, 500] {
            assert!(alarm.ring_at(at + Duration::from_millis(millis)));
        }
        assert!(alarm.ring_at(at - Duration::from_millis(2)));
        assert!(alarm.ring_at(at - Duration::from_secs(1)));
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [at, at - Duration::from_secs(1)]);
    }
}

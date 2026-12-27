//! What ends, or is told anew, some time after it began.

use std::time::Duration;

use rune::Tx;

use super::LEAVES;
use crate::alarm::Alarm;
use crate::feed::Work;
use crate::state::{AppState, Overlay};
use crate::ui::{crumbs, service};

/// Has the dot at the top beat now and then while atmosd is there and somebody is in the window. In
/// between nothing is drawn for it. Says whether it does now.
///
/// Every frame of a beat draws all of the window, and on a page where nothing changes that is nearly all
/// it does: so it is short, and not often.
pub(super) fn beat(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const EVERY: f64 = 10.0;
    if s.away || s.feed.frame().look.still || s.feed.lost().is_some() || !s.feed.heard() {
        return false;
    }
    let left = s.beat_at + EVERY - clock;
    if left > 0.0 {
        s.alarm.wake_after(tx, Duration::from_secs_f64(left));
        return false;
    }
    s.beat_at = clock;
    s.beats = s.beats.wrapping_add(1);
    s.alarm.wake_after(tx, Duration::from_secs_f64(EVERY));
    true
}

/// Goes on to what is to be done next while something is under way, as when to speak and when to listen. Says whether
/// that changed.
pub(super) fn staged(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let Some(staged) = &mut s.staged else { return false };
    if s.feed.work(&staged.key) != Some(&Work::Busy) {
        s.staged = None;
        return true;
    }
    let passed = clock - *staged.begun.get_or_insert(clock);
    let begun = staged.stages.iter().filter(|stage| stage.after <= passed).count();
    if let Some(next) = staged.stages.get(begun) {
        s.alarm.wake_after(tx, Duration::from_secs_f64(next.after - passed));
    }
    std::mem::replace(&mut staged.at, begun.saturating_sub(1)) != staged.at
}

/// Brings up to date what the controls say about their last changes, a moment after the focus moved.
/// In the same moment, the control that is being left would still be read out.
pub(super) fn known(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const MOMENT: f64 = 0.3;
    if std::mem::take(&mut s.focus.moving) {
        s.focus.known_at = Some(clock + MOMENT);
    }
    let Some(at) = s.focus.known_at else { return false };
    if clock < at {
        s.alarm.wake_after(tx, Duration::from_secs_f64(at - clock));
        return false;
    }
    s.know()
}

/// Notes how long atmosd has been gone. One that was only restarted is back before anybody has to
/// know. Says whether what there is to tell has changed.
pub(super) fn gone(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const PATIENCE: f64 = 2.0;
    if s.feed.lost().is_none() {
        let told = s.gone.take().is_some_and(|(_, told)| told);
        if told {
            tx.motion(LEAVES);
        }
        return told;
    }
    let (since, told) = s.gone.get_or_insert((clock, false));
    let left = *since + PATIENCE - clock;
    if *told {
        return false;
    }
    // Nothing in the menu of a setting can be chosen any more. It goes first, so that the focus is with its button
    // by the time that this can't be used either.
    if left <= 0.0
        && matches!(&s.overlay, Some(Overlay::Menu(of)) if ![service::MENU, crumbs::MENU].contains(&of.as_str()))
    {
        s.alarm.wake_after(tx, Duration::ZERO);
        s.dismiss();
        return true;
    }
    *told = left <= 0.0;
    if !*told {
        s.alarm.wake_after(tx, Duration::from_secs_f64(left));
    }
    *told
}

/// Sets where the keys took a slider, or what they chose, once they rest. Says whether they do.
pub(super) fn nudged(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    // Longer than between the repeats of a key, and than its first wait on most keyboards.
    const REST: f64 = 0.3;
    let (nudged, picked) = (s.hand.nudged.as_mut().map(|n| &mut n.until), s.hand.picked.as_mut().map(|p| &mut p.until));
    let Some(until) = nudged.or(picked) else { return false };
    let left = *until.get_or_insert(clock + REST) - clock;
    if left <= 0.0 {
        s.settle_nudge();
        return true;
    }
    s.alarm.wake_after(tx, Duration::from_secs_f64(left));
    false
}

/// Takes the word of a copy button back after a moment. Says whether it did.
pub(super) fn copied(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const SAID: f64 = 2.0;
    is_over(&s.alarm, &mut s.copied, SAID, clock, tx)
}

/// Has tooltips wait again, a moment after the last one. Says whether they do from now on.
pub(super) fn tips_cooled(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const NEXT: f64 = 0.3;
    is_over(&s.alarm, &mut s.tips.left, NEXT, clock, tx)
}

/// Has Return press what search led to, a moment after that got the focus.
pub(super) fn calmed(s: &mut AppState, clock: f64, tx: &mut Tx) {
    const TWICE: f64 = 0.5;
    is_over(&s.alarm, &mut s.arrival.landed, TWICE, clock, tx);
}

/// Forgets something that lasts so many `seconds` once they are over. Says whether they are.
fn is_over(alarm: &Alarm, what: &mut Option<(String, Option<f64>)>, seconds: f64, clock: f64, tx: &mut Tx) -> bool {
    let Some((_, until)) = what else { return false };
    let left = *until.get_or_insert(clock + seconds) - clock;
    if left <= 0.0 {
        *what = None;
        return true;
    }
    alarm.wake_after(tx, Duration::from_secs_f64(left));
    false
}

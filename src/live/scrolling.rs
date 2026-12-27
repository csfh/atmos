//! Where the page and the sidebar are scrolled to.

use std::time::Duration;

use rune::Tx;

use crate::hub::Hub;
use crate::metrics::State;
use crate::pages;
use crate::state::{AppState, Followed, Landing, Overlay, Revealed, Ringed, page_key};
use crate::ui::kit::safe;

/// Leaves what has the pointer or the keyboard where it is on the screen as rows come and go above it: a button that was just pressed may have added one there, and the next one must not be
/// somewhere else.
pub(super) fn steady_page(s: &AppState, had: Option<(String, usize)>, tx: &mut Tx) {
    // This would stop a page that is still moving.
    let still = s.scroll.at.get()[0] == s.scroll.before;
    if let Some((key, rows)) = s.still.above.as_ref().filter(|_| still)
        && had.is_some_and(|had| had.0 == *key && had.1 != *rows)
    {
        tx.keep_on_screen(key);
    }
}

/// How many readings of a page are still to come.
pub(super) fn waiting(s: &AppState, hub: Hub) -> usize {
    pages::metrics(hub).iter().filter(|m| s.metrics.awaits(**m)).count()
}

/// Keeps the open page in view in the sidebar: when another is opened, and when the list of pages is
/// back after a search or is laid out anew, which loses its place. It is at its top then, unless the page would
/// be out of sight, so that the first pages aren't gone for nothing. The same goes when the window gets another
/// height, as it does when the desktop makes room for the next one.
pub(super) fn reveal(s: &mut AppState, tx: &mut Tx) {
    /// What is left below the open page, for some of those after it.
    const AFTER: f32 = 100.0;
    let (hub, Some(pages)) = (s.active_hub, s.sidebar.shown.get()) else {
        // The search results are there instead.
        s.sidebar.revealed = None;
        return;
    };
    let Some(room) = s.sidebar.height.get() else { return };
    let (item, [at, most]) = (format!("nav-{}", hub.slug()), s.sidebar.scrolled.get());
    // Clear of where the list fades out at its lower edge.
    let seen =
        |room: f32| s.sidebar.row.get().is_some_and(|(from, to)| from >= at && to + rune::tok::space::S3 <= at + room);
    let mut now = Revealed { hub, pages, room, placed: false, landed: None };
    let place = match s.sidebar.revealed {
        Some(before) if (before.hub, before.pages) == (hub, pages) => {
            let landed = before.landed.unwrap_or(at);
            now.placed = before.placed && (at - landed.min(most)).abs() <= 1.0;
            now.landed = Some(landed);
            // Whoever has scrolled it keeps their place, as long as that shows the page as well as before.
            room != before.room && (now.placed || seen(before.room) && !seen(room))
        }
        Some(before) if before.pages == pages => {
            tx.scroll_into_view(item.clone());
            false
        }
        _ => {
            now.placed = true;
            true
        }
    };
    if place {
        now.landed = None;
        tx.scroll_key_to(item, (room - AFTER).max(room / 2.0));
    }
    s.sidebar.revealed = Some(now);
}

/// Keeps what is being used in view when the window gets another size: the button that a menu belongs to, and the result
/// that Return opens.
pub(super) fn hold(s: &mut AppState, tx: &mut Tx) {
    // What was pressed with the right button isn't under them anymore.
    (s.menu.context, s.menu.editing) = (None, None);
    let result =
        s.searching().then(|| s.found()).and_then(|found| found.get(s.highlighted(&found)).map(pages::Found::row));
    if let Some(Overlay::Menu(key)) = &s.overlay {
        tx.scroll_into_view(format!("{key}-trigger"));
        tx.instant();
    } else if let Some(row) = result {
        tx.scroll_into_view_in("nav-scroll", row);
        tx.instant();
    }
}

/// The key of the room that the search of a list takes together with the first of its rows.
pub fn with_results(key: &str) -> String {
    format!("{key} with results")
}

/// Scrolls to what the page was opened for. Lists above it that come later push it away, so it is
/// scrolled to again with each reading, until all are there.
pub(super) fn scroll_on(s: &mut AppState, tx: &mut Tx) {
    let Some(key) = s.scroll.to.clone() else { return };
    let waiting = waiting(s, s.active_hub);
    let [at, most] = s.scroll.at.get();
    if let Some(before) = s.arrival.followed.as_mut().filter(|before| before.key == key) {
        let landed = *before.landed.get_or_insert(at);
        if (at - landed.min(most)).abs() > 1.0 {
            // Whoever scrolls meanwhile knows better.
            (s.scroll.to, s.arrival.followed) = (None, None);
            return;
        }
        if before.waiting == waiting {
            return;
        }
    }
    let is_row = |sought: &String| safe(sought) == key && pages::is_row(s.active_hub, sought);
    if s.arrival.sought.as_ref().is_some_and(is_row) {
        // With what is around it, not at the edge of the window.
        tx.scroll_center(key.clone());
    } else {
        // The search of a list with some of what it finds, and in a low window at least the search.
        tx.scroll_into_view(with_results(&key));
        tx.scroll_into_view(key.clone());
        // Of a section that is higher than the window, where it begins.
        tx.scroll_into_view(format!("{key}/heading"));
    }
    // What is in a dialog doesn't wait for the page.
    if waiting == 0 || s.overlay.is_some() {
        (s.scroll.to, s.arrival.followed) = (None, None);
    } else {
        s.arrival.followed = Some(Followed { key, waiting, landed: None });
    }
}

/// Lets go of the focus that waits for what the page was opened for, which gets it once it is there.
/// Another search has it by itself. Says whether it did.
pub(super) fn land(s: &mut AppState) -> bool {
    if s.searching() {
        return s.arrival.landing.take().is_some();
    }
    if let Some(Ringed::In(_, left @ 1..)) = &mut s.arrival.ringed {
        *left -= 1;
        return true;
    }
    let Some(Landing::At(row, of)) = s.arrival.landing.as_ref().filter(|_| s.arrival.seeking.is_none()) else {
        return false;
    };
    let read = of.iter().all(|m| s.metrics.get(*m).state != State::Pending);
    if read {
        if std::mem::take(&mut s.arrival.hasty) {
            s.arrival.ringed = Some(Ringed::In(row.clone(), 2));
        }
        s.arrival.landed = Some((row.clone(), None));
        s.arrival.landing = Some(Landing::Start);
    }
    read
}

/// Scrolls a page that was gone back to where it was left. Until its readings are there it may be
/// too short for that.
pub(super) fn resume(s: &mut AppState, tx: &mut Tx) {
    let Some(y) = s.scroll.resume else { return };
    let [at, most] = s.scroll.at.get();
    let waiting = waiting(s, s.active_hub) > 0;
    // Whoever scrolls meanwhile knows better.
    let moved = at > 0.0 && (at - y.min(most)).abs() > 1.0;
    if !moved {
        tx.scroll_to_instant(page_key(s.active_hub), 0.0, y);
    }
    if moved || !waiting {
        s.scroll.resume = None;
    }
}

/// Scrolls the page while a favorite is held at its edge, so that it can go to a place that is out of sight, and
/// keeps it under the pointer however the page is scrolled. Says whether it moved.
pub(super) fn carry(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let [at, most] = s.scroll.at.get();
    let Some(held) = &mut s.hand.carried else { return false };
    let before = std::mem::replace(&mut held.scrolled[1], at);
    let speed = held.scrolls();
    let last = held.at.replace(clock).unwrap_or(clock);
    // After a frame that took long, it goes on from where it is.
    let to = (at + speed * (clock - last).min(0.05) as f32).clamp(0.0, most.max(0.0));
    if speed == 0.0 || (speed < 0.0 && at <= 0.0) || (speed > 0.0 && at >= most) {
        held.at = None;
    } else {
        s.alarm.wake_after(tx, Duration::ZERO);
    }
    if to != at {
        held.scrolled[1] = to;
        tx.scroll_to_instant(page_key(s.active_hub), 0.0, to);
    }
    to != before
}

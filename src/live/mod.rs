//! Per-frame upkeep: what atmosd has sent is taken in, and what takes a while goes on.

mod measuring;
mod moments;
mod scrolling;

use std::time::Duration;

use rune::{Spring, Tx};

use crate::state::{AppState, Pages};
use crate::ui::enter;
use measuring::measure;
use moments::{beat, calmed, copied, gone, known, nudged, staged, tips_cooled};
use scrolling::{carry, hold, land, resume, reveal, scroll_on, steady_page};

/// What arrives within these seconds after a page was opened is just there, and what a placeholder
/// stood for always is. Fading it in would take longer than reading it did.
const AT_ONCE: f64 = 0.2;

/// How long a window waits to know how the desktop looks. Mostly that is a few milliseconds.
const PATIENCE: Duration = Duration::from_millis(400);

/// What the page made room for leaves faster than it came.
const LEAVES: Spring = Spring::new(0.2, 0.0);

/// Has the window open like the last one, so that nothing moves right after.
pub fn begin(s: &mut AppState) {
    s.feed.show(s.active_hub);
    s.feed.wait_to_open();
    if let Some(desktop) = s.following.first(PATIENCE) {
        s.desktop = desktop;
    }
    s.follow_views();
}

/// Goes with how the desktop looks by now. Says whether that is another way.
fn follow_desktop(s: &mut AppState, tx: &mut Tx) -> bool {
    let news = s.following.news();
    if let Some(desktop) = news {
        s.desktop = desktop;
    }
    let palette = Some(s.desktop.palette);
    if std::mem::replace(&mut s.painted, palette).is_some_and(|before| Some(before) != palette) {
        // Another theme is there at once. Halfway from dark to light, the text would be as gray as the page.
        tx.settle();
    }
    news.is_some()
}

/// Rune's poll hook. Says whether the view changed.
pub fn poll(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let called = follow(s, clock, tx);
    let read = take_in(s, clock, tx);
    let went_on = go_on(s, clock, tx);
    let told = tell(s, clock, tx);
    called | read | went_on | told
}

/// Catches up with what happened to the window since the last frame: a page was opened, or its size is another. Says
/// whether somebody asked for this window.
fn follow(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    s.hand.dropped = false;
    // It was drawn once by now.
    let fetched = std::mem::take(&mut s.arrival.fetching);
    let called = s.go_as_asked() | fetched;
    if called {
        tx.instant();
        s.alarm.wake_after(tx, Duration::ZERO);
    }
    if s.titled != Some(s.active_hub) {
        s.titled = Some(s.active_hub);
        s.opened_at = clock;
        tx.instant();
        tx.set_title(format!("{} – Atmos", s.active_hub.label()));
    }
    let room = s.room.get();
    if s.room_before.is_some() && s.room_before != room {
        hold(s, tx);
    }
    s.room_before = room;
    reveal(s, tx);
    if s.sidebar.shown.get() == Some(Pages::Folded) && !s.search.open {
        // The field left with the focus, and Rune only takes it from one that is there.
        s.search.field.focused = false;
    }
    if let Some(menu) = &s.menu.editing {
        let edit = if menu.field == "search" { Some(&s.search.field) } else { s.form.fields.get(&menu.field) };
        // It goes with the keyboard, and with its field.
        if !edit.is_some_and(|edit| edit.focused) {
            s.menu.editing = None;
        }
    }
    called
}

/// Has atmosd look for what is typed, and takes in what it has sent. Says whether that is something new.
fn take_in(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    s.follow_searches();
    let asked = s.feed.frame().trials.len();
    let changed = s.feed.receive() | follow_desktop(s, tx);
    if changed {
        if s.follow_views() {
            // The names and the icons of the sidebar alone would be seen through each other.
            tx.instant();
        }
        let had = s.still.above.clone();
        s.look_again();
        s.hold_rows();
        steady_page(s, had, tx);
        // On their way to other places, rows would lie over each other and over the one that leaves.
        let moved = s.rows_changed();
        if s.feed.awaited() || moved || clock - s.opened_at < AT_ONCE {
            tx.instant();
        } else if s.feed.frame().trials.len() < asked {
            tx.motion(LEAVES);
        }
    }
    s.scroll.before = s.scroll.at.get()[0];
    s.note_wallpaper();
    measure(s);
    s.memory.keep();
    changed
}

/// Brings the page and the focus to where they are going. Says whether that changed anything.
fn go_on(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    // What is found from here on has to be drawn once before it can have the focus.
    let landed = land(s);
    let entered = enter(s, tx);
    let arrived = s.arrive();
    calmed(s, clock, tx);
    if arrived {
        // The focus goes on to the row with the next frame.
        s.alarm.wake_after(tx, Duration::ZERO);
    }
    scroll_on(s, tx);
    resume(s, tx);
    let carried = carry(s, clock, tx);
    // Each is settled, also when one before it was.
    let settled = s.finish()
        | s.settle_file()
        | s.settle_check()
        | s.settle_pick()
        | s.settle_called_off()
        | s.settle_display()
        | s.feed.follow_pictures();
    if let Some(row) = s.arrival.added.take() {
        tx.scroll_into_view(row);
    }
    entered | arrived | landed | carried | settled
}

/// Brings up to date what is only said for a while. Says whether anything is another way now.
fn tell(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let (told, next) = s.tell(clock);
    if let Some(seconds) = next {
        s.alarm.wake_after(tx, Duration::from_secs_f64(seconds.max(0.0)));
    }
    s.drop_spent_tip();
    // The bar that asks whether to keep a change counts down.
    let counting = !s.feed.frame().trials.is_empty();
    if counting {
        s.alarm.wake_after(tx, Duration::from_millis(500));
    }
    let timed = [copied, tips_cooled, gone, nudged, known, staged, beat];
    let changed = timed.into_iter().fold(false, |changed, of| of(s, clock, tx) | changed);
    changed | told | counting
}

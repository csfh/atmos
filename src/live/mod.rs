//! Per-frame upkeep: atmosd is asked for what the open page shows, and what it sent is taken in.

mod moments;
mod samples;
mod scrolling;
#[cfg(test)]
mod tests;

use std::time::Duration;

use rune::{Spring, Tx};

pub use samples::{RECENT, STEP};
pub use scrolling::with_results;

use crate::memory::Memory;
use crate::metrics::{AppearanceColorsRow, Metric, State};
use crate::pages;
use crate::state::{AppState, Pages};
use crate::ui::{charts, page};
use moments::{age, beat, calmed, copied, gone, known, listening, nudged, tips_cooled};
use samples::sample;
use scrolling::{carry, hold, land, resume, reveal, scroll_on, steady_page, waiting};

/// What arrives within these seconds after a page was opened is just there, and what a placeholder
/// stood for always is. Fading it in would take longer than reading it did.
const AT_ONCE: f64 = 0.2;

/// What the page made room for leaves faster than it came.
const LEAVES: Spring = Spring::new(0.2, 0.0);

/// Has the window open like the last one, so that nothing moves right after.
pub fn begin(s: &mut AppState) {
    s.metrics.watch(&s.followed_metrics());
    s.metrics.wait_for(&pages::OWN);
    recall(s);
    s.follow_views();
}

/// Takes in how the last window looked, once atmosd has said so.
fn recall(s: &mut AppState) {
    if let Some(last) = s.metrics.last_window() {
        s.recall(Memory::read(&last));
    }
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
    let called = s.follow_call() | fetched;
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
    if let Some((title, asks, call)) = s.form.wants_file.take() {
        s.with_file(&title, asks, call, tx);
    }
    called
}

/// Asks atmosd for what the open page needs, and takes in what it has sent. Says whether that is something new.
fn take_in(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let near = std::mem::take(&mut s.near);
    s.near = near.into_iter().filter(|&hub| hub != s.active_hub && waiting(s, hub) > 0).collect();
    s.metrics.watch(&s.followed_metrics());
    s.metrics.follow_charts(&pages::charts(s.active_hub, s.views.span), clock);
    let asked = s.metrics.trials().len();
    let changed = s.metrics.receive();
    recall(s);
    if changed {
        let colors = Some(s.palette());
        if std::mem::replace(&mut s.painted, colors).is_some_and(|before| Some(before) != colors) {
            // Another theme is there at once. Halfway from dark to light, the text would be as gray as the page.
            tx.settle();
        }
        remember(s);
        if s.follow_views() {
            // The names and the icons of the sidebar alone would be seen through each other.
            tx.instant();
        }
        let had = s.still.above.clone();
        s.look_again();
        s.hold_rows();
        steady_page(s, had, tx);
        s.metrics.forget_turned();
        // On their way to other places, rows would lie over each other and over the one that leaves.
        let moved = s.rows_changed();
        if s.metrics.awaited || moved || clock - s.opened_at < AT_ONCE {
            tx.instant();
        } else if s.metrics.trials().len() < asked {
            tx.motion(LEAVES);
        }
    }
    s.scroll.before = s.scroll.at.get()[0];
    s.note_wallpaper();
    measure(s);
    if let Some(news) = s.memory.news()
        && s.metrics.keep_window(&news)
    {
        s.memory.told();
    }
    changed
}

/// Brings the page and the focus to where they are going. Says whether that changed anything.
fn go_on(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let landed = land(s);
    calmed(s, clock, tx);
    let sought = s.seek();
    if sought {
        // The focus goes on to the row with the next frame.
        s.alarm.wake_after(tx, Duration::ZERO);
    }
    scroll_on(s, tx);
    resume(s, tx);
    let carried = carry(s, clock, tx);
    let settled = s.settle_check() | s.settle_dialog() | s.settle_arrangement() | s.metrics.follow_pictures();
    let added = s.show_added(clock);
    if let Some(row) = &added {
        tx.scroll_into_view(row.clone());
    }
    landed | sought | carried | settled | added.is_some()
}

/// Brings up to date what is only said for a while, or says how long ago something was. Says whether anything is
/// another way now.
fn tell(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let (told, next) = s.tell(clock);
    if let Some(seconds) = next {
        s.alarm.wake_after(tx, Duration::from_secs_f64(seconds.max(0.0)));
    }
    s.drop_spent_tip();
    let (settled, next) = s.metrics.settle_asked();
    if let Some(left) = next {
        s.alarm.wake_after(tx, left);
    }
    // The bar that asks whether to keep a change counts down.
    let counting = !s.metrics.trials().is_empty();
    if counting {
        s.alarm.wake_after(tx, Duration::from_millis(500));
    }
    let timed = [age, copied, tips_cooled, gone, nudged, known, listening, beat];
    let changed = timed.into_iter().fold(sample(s), |changed, of| of(s, clock, tx) | changed);
    changed | told | settled | counting
}

/// Remembers the room that the lists of the page take, once for each time it is opened.
fn measure(s: &mut AppState) {
    let read = pages::metrics(s.active_hub).into_iter().filter_map(|metric| {
        let now = s.metrics.get(metric);
        match now.state {
            State::Ok => Some((metric, pages::lacks(s, metric).map(Into::into))),
            State::Unavailable => Some((metric, now.reason.clone())),
            _ => None,
        }
    });
    let read: Vec<_> = read.collect();
    s.memory.remember_missing(read.into_iter());
    // Some lists are made of several readings.
    let whole = waiting(s, s.active_hub) == 0;
    // One that couldn't be read will take another room the next time.
    let read = |s: &AppState, table| {
        !s.metrics.is_dated(table) && matches!(s.metrics.get(table).state, State::Ok | State::Unavailable)
    };
    let new: Vec<_> = page::lists(s.active_hub)
        .filter(|_| whole)
        .filter(|(key, table, _)| !s.measured.contains(key) && read(s, *table))
        .map(|(key, _, room)| (key, room(s)))
        .collect();
    let legends: Vec<_> = pages::charts(s.active_hub, s.views.span)
        .iter()
        .filter_map(|chart| charts::legend(s, chart.metric))
        .filter(|(key, room)| s.memory.lists.get(key) != Some(room))
        .collect();
    if !legends.is_empty() {
        s.memory.remember_lists(legends);
    }
    if !new.is_empty() {
        s.measured.extend(new.iter().map(|(key, _)| key.clone()));
        s.memory.remember_lists(new);
    }
}

/// Keeps what the next start needs: the size of the text, the corners, and the theme.
fn remember(s: &mut AppState) {
    if let Some(size) = s.metrics.number(Metric::AppearanceTextSize) {
        s.memory.remember_text_size(size);
    }
    if let Some(px) = s.metrics.number(Metric::WindowsRounding) {
        s.memory.remember_rounding(px);
    }
    let colors = s.metrics.table::<AppearanceColorsRow>();
    if !colors.is_empty() {
        let used = |name: &str| matches!(name, "background" | "foreground" | "accent");
        s.memory.remember_colors(colors.into_iter().filter(|c| used(&c.name)).map(|c| (c.name, c.value)).collect());
    }
}

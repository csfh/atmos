//! Per-frame upkeep: atmosd is asked for what the open page shows, and what it sent is taken in.

use std::time::Duration;

use rune::{Spring, Tx};

use crate::alarm::Alarm;
use crate::hub::Hub;
use crate::metrics::{Action, AppearanceColorsRow, AtmosTrialsRow, Chart, Metric, State, Work};
use crate::pages;
use crate::state::{AppState, Followed, Landing, Overlay, Pages, Revealed, Ringed, page_key};
use crate::ui::kit::safe;
use crate::ui::{charts, crumbs, page, service};

/// How far back the recent samples of processor usage go, in milliseconds.
pub const RECENT: i64 = 120_000;
/// What one point of it stands for. atmosd reads the processor this often while no window is open.
pub const STEP: i64 = 10_000;

/// Seconds after which what says how long ago something was is written again.
const AGES: f64 = 30.0;

/// What arrives within these seconds after a page was opened is just there, and what a placeholder
/// stood for always is. Fading it in would take longer than reading it did.
const AT_ONCE: f64 = 0.2;

/// What the page made room for leaves faster than it came.
const LEAVES: Spring = Spring::new(0.2, 0.0);

/// Rune's poll hook. Says whether the view changed.
pub fn poll(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    s.dropped = false;
    // It was drawn once by now.
    let fetched = std::mem::take(&mut s.fetching);
    let called = s.follow_call();
    if called || fetched {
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
    if s.pages_shown.get() == Some(Pages::Folded) && !s.search_open {
        // The field left with the focus, and Rune only takes it from one that is there.
        s.search.focused = false;
    }
    if let Some(menu) = &s.editing {
        let edit = if menu.field == "search" { Some(&s.search) } else { s.fields.get(&menu.field) };
        // It goes with the keyboard, and with its field.
        if !edit.is_some_and(|edit| edit.focused) {
            s.editing = None;
        }
    }
    if let Some((title, asks, call)) = s.wants_file.take() {
        s.with_file(&title, asks, call, tx);
    }
    let near = std::mem::take(&mut s.near);
    s.near = near.into_iter().filter(|&hub| hub != s.active_hub && waiting(s, hub) > 0).collect();
    s.metrics.watch(&s.followed_metrics());
    s.metrics.follow_charts(&pages::charts(s.active_hub, s.span), clock);
    let asked = s.metrics.table::<AtmosTrialsRow>().len();
    let changed = s.metrics.receive();
    if changed {
        let colors = Some(s.palette());
        if std::mem::replace(&mut s.painted, colors).is_some_and(|before| Some(before) != colors) {
            // Another theme is there at once. Halfway from dark to light, the text would be as gray as the page.
            tx.settle();
        }
        remember(s);
        if s.note_logged() {
            s.metrics.watch(&s.followed_metrics());
        }
        let had = s.above.clone();
        s.look_again();
        s.hold_rows();
        steady_page(s, had, tx);
        let trials = s.metrics.table::<AtmosTrialsRow>();
        s.metrics.forget_trials(&trials);
        // On their way to other places, rows would lie over each other and over the one that leaves.
        let moved = s.rows_changed();
        if s.metrics.awaited || moved || clock - s.opened_at < AT_ONCE {
            tx.instant();
        } else if trials.len() < asked {
            tx.motion(LEAVES);
        }
    }
    s.scrolled_before = s.scrolled.get()[0];
    s.note_wallpaper();
    measure(s);
    let landed = land(s);
    calmed(s, clock, tx);
    let sought = s.seek();
    if sought {
        // The focus goes on to the row with the next frame.
        s.alarm.wake_after(tx, Duration::ZERO);
    }
    follow(s, tx);
    resume(s, tx);
    let carried = carry(s, clock, tx);
    let sampled = sample(s);
    let aged = age(s, clock, tx);
    let settled = s.settle_check() | s.settle_dialog() | s.settle_arrangement() | s.pictures.get_mut().arrived();
    let added = s.show_added(clock);
    if let Some(row) = &added {
        tx.scroll_into_view(row.clone());
    }
    let (told, next) = s.tell(clock);
    if let Some(seconds) = next {
        s.alarm.wake_after(tx, Duration::from_secs_f64(seconds.max(0.0)));
    }
    let copied = copied(s, clock, tx);
    let cooled = tips_cooled(s, clock, tx);
    let gone = gone(s, clock, tx);
    let nudged = nudged(s, clock, tx);
    let known = known(s, clock, tx);
    let (read, next) = s.metrics.settle_asked();
    if let Some(left) = next {
        s.alarm.wake_after(tx, left);
    }
    let listening = listening(s, clock, tx);
    let beaten = beat(s, clock, tx);
    // The bar that asks whether to keep a change counts down.
    let counting = !s.metrics.table::<AtmosTrialsRow>().is_empty();
    if counting {
        s.alarm.wake_after(tx, Duration::from_millis(500));
    }
    changed
        || called
        || fetched
        || carried
        || sampled
        || aged
        || settled
        || told
        || copied
        || cooled
        || gone
        || nudged
        || known
        || read
        || listening
        || beaten
        || counting
        || landed
        || sought
        || added.is_some()
}

/// Leaves what has the pointer or the keyboard where it is on the screen as rows come and go above it: a button that was just pressed may have added one there, and the next one must not be
/// somewhere else.
fn steady_page(s: &AppState, had: Option<(String, usize)>, tx: &mut Tx) {
    // This would stop a page that is still moving.
    let still = s.scrolled.get()[0] == s.scrolled_before;
    if let Some((key, rows)) = s.above.as_ref().filter(|_| still)
        && had.is_some_and(|had| had.0 == *key && had.1 != *rows)
    {
        tx.keep_on_screen(key);
    }
}

/// Has the dot at the top beat now and then while atmosd is there and somebody is in the window. In
/// between nothing is drawn for it. Says whether it does now.
///
/// Every frame of a beat draws all of the window, and on a page where nothing changes that is nearly all
/// it does: so it is short, and not often.
fn beat(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const EVERY: f64 = 10.0;
    let still = s.metrics.flag(Metric::AccessibilityReduceMotion) == Some(true);
    if s.away || still || s.metrics.lost().is_some() || !s.metrics.heard() {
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

/// Follows the test of the microphone, which first records and then plays, so that its row can say
/// when to speak. Says whether that changed.
fn listening(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    // As long as atmosd records, and what starting that takes.
    const SPEAKS: f64 = 3.1;
    if s.metrics.work(Action::AudioTestMicrophone.name()) != Some(&Work::Busy) {
        return s.listening.take().is_some();
    }
    let new = s.listening.is_none();
    let (since, plays) = s.listening.get_or_insert((clock, false));
    let left = *since + SPEAKS - clock;
    if left > 0.0 {
        s.alarm.wake_after(tx, Duration::from_secs_f64(left));
        return new;
    }
    !std::mem::replace(plays, true)
}

/// Brings up to date what the controls say about their last changes, a moment after the focus moved.
/// In the same moment, the control that is being left would still be read out.
fn known(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const MOMENT: f64 = 0.3;
    if std::mem::take(&mut s.moving) {
        s.known_at = Some(clock + MOMENT);
    }
    let Some(at) = s.known_at else { return false };
    if clock < at {
        s.alarm.wake_after(tx, Duration::from_secs_f64(at - clock));
        return false;
    }
    s.know()
}

/// Notes how long atmosd has been gone. One that was only restarted is back before anybody has to
/// know. Says whether what there is to tell has changed.
fn gone(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const PATIENCE: f64 = 2.0;
    if s.metrics.lost().is_none() {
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
fn nudged(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    // Longer than between the repeats of a key, and than its first wait on most keyboards.
    const REST: f64 = 0.3;
    let (nudged, picked) = (s.nudged.as_mut().map(|n| &mut n.until), s.picked.as_mut().map(|p| &mut p.until));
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
fn copied(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const SAID: f64 = 2.0;
    is_over(&s.alarm, &mut s.copied, SAID, clock, tx)
}

/// Has tooltips wait again, a moment after the last one. Says whether they do from now on.
fn tips_cooled(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const NEXT: f64 = 0.3;
    is_over(&s.alarm, &mut s.tip_left, NEXT, clock, tx)
}

/// Has Return press what search led to, a moment after that got the focus.
fn calmed(s: &mut AppState, clock: f64, tx: &mut Tx) {
    const TWICE: f64 = 0.5;
    is_over(&s.alarm, &mut s.landed, TWICE, clock, tx);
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

/// How many readings of a page are still to come.
fn waiting(s: &AppState, hub: Hub) -> usize {
    pages::metrics(hub).iter().filter(|m| s.metrics.awaits(**m)).count()
}

/// Keeps the open page in view in the sidebar: when another is opened, and when the list of pages is
/// back after a search or is laid out anew, which loses its place. It is at its top then, unless the page would
/// be out of sight, so that the first pages aren't gone for nothing. The same goes when the window gets another
/// height, as it does when the desktop makes room for the next one.
fn reveal(s: &mut AppState, tx: &mut Tx) {
    /// What is left below the open page, for some of those after it.
    const AFTER: f32 = 100.0;
    let (hub, Some(pages)) = (s.active_hub, s.pages_shown.get()) else {
        // The search results are there instead.
        s.revealed = None;
        return;
    };
    let Some(room) = s.pages_room.get() else { return };
    let (item, [at, most]) = (format!("nav-{}", hub.slug()), s.pages_scrolled.get());
    // Clear of where the list fades out at its lower edge.
    let seen =
        |room: f32| s.page_row.get().is_some_and(|(from, to)| from >= at && to + rune::tok::space::S3 <= at + room);
    let mut now = Revealed { hub, pages, room, placed: false, landed: None };
    let place = match s.revealed {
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
    s.revealed = Some(now);
}

/// Keeps what is being used in view when the window gets another size: the button that a menu belongs to, and the result
/// that Return opens.
fn hold(s: &mut AppState, tx: &mut Tx) {
    // What was pressed with the right button isn't under them anymore.
    (s.context, s.editing) = (None, None);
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
fn follow(s: &mut AppState, tx: &mut Tx) {
    let Some(key) = s.scroll_to.clone() else { return };
    let waiting = waiting(s, s.active_hub);
    let [at, most] = s.scrolled.get();
    if let Some(before) = s.followed.as_mut().filter(|before| before.key == key) {
        let landed = *before.landed.get_or_insert(at);
        if (at - landed.min(most)).abs() > 1.0 {
            // Whoever scrolls meanwhile knows better.
            (s.scroll_to, s.followed) = (None, None);
            return;
        }
        if before.waiting == waiting {
            return;
        }
    }
    let is_row = |sought: &String| safe(sought) == key && pages::is_row(s.active_hub, sought);
    if s.sought.as_ref().is_some_and(is_row) {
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
        (s.scroll_to, s.followed) = (None, None);
    } else {
        s.followed = Some(Followed { key, waiting, landed: None });
    }
}

/// Lets go of the focus that waits for what the page was opened for, which gets it once it is there.
/// Another search has it by itself. Says whether it did.
fn land(s: &mut AppState) -> bool {
    if s.searching() {
        return s.landing.take().is_some();
    }
    if let Some(Ringed::In(_, left @ 1..)) = &mut s.ringed {
        *left -= 1;
        return true;
    }
    let Some(Landing::At(row, of)) = s.landing.as_ref().filter(|_| s.seeking.is_none()) else { return false };
    let read = of.iter().all(|m| s.metrics.get(*m).state != State::Pending);
    if read {
        if std::mem::take(&mut s.hasty) {
            s.ringed = Some(Ringed::In(row.clone(), 2));
        }
        s.landed = Some((row.clone(), None));
        s.landing = Some(Landing::Start);
    }
    read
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
    s.prefs.remember_missing(read.into_iter());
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
    let legends: Vec<_> = pages::charts(s.active_hub, s.span)
        .iter()
        .filter_map(|chart| charts::legend(s, chart.metric))
        .filter(|(key, room)| s.prefs.lists.get(key) != Some(room))
        .collect();
    if !legends.is_empty() {
        s.prefs.remember_lists(legends);
    }
    if !new.is_empty() {
        s.measured.extend(new.iter().map(|(key, _)| key.clone()));
        s.prefs.remember_lists(new);
    }
}

/// Scrolls a page that was gone back to where it was left. Until its readings are there it may be
/// too short for that.
fn resume(s: &mut AppState, tx: &mut Tx) {
    let Some(y) = s.resume else { return };
    let [at, most] = s.scrolled.get();
    let waiting = waiting(s, s.active_hub) > 0;
    // Whoever scrolls meanwhile knows better.
    let moved = at > 0.0 && (at - y.min(most)).abs() > 1.0;
    if !moved {
        tx.scroll_to_instant(page_key(s.active_hub), 0.0, y);
    }
    if moved || !waiting {
        s.resume = None;
    }
}

/// Scrolls the page while a favorite is held at its edge, so that it can go to a place that is out of sight, and
/// keeps it under the pointer however the page is scrolled. Says whether it moved.
fn carry(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    let [at, most] = s.scrolled.get();
    let Some(held) = &mut s.carried else { return false };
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

/// Keeps the recent samples, with those that atmosd recorded before the page was open. Says whether
/// there are others, which may equal the last.
fn sample(s: &mut AppState) -> bool {
    /// Samples further apart than this don't belong together. atmosd records one every ten seconds.
    const GAP: i64 = 30_000;
    let mut new = false;
    let usage = s.metrics.get(Metric::CpuUsage);
    let (at, now) = (usage.at, usage.number());
    let last = s.recent.last().map(|(at, _)| *at);
    if let Some(v) = now.filter(|_| last.is_none_or(|last| at > last)) {
        if last.is_none_or(|last| at - last > GAP) {
            s.recent.clear();
            s.metrics.look_back(&Chart { metric: Metric::CpuUsage, span_ms: RECENT + GAP, points: 15 });
        }
        s.recent.push((at, v as f32));
        // The last one that is too old says where the line comes from, and all of its step are averaged.
        let old = s.recent.partition_point(|(then, _)| at - then > RECENT + 2 * STEP);
        s.recent.drain(..old.saturating_sub(1));
        new = true;
    }
    if let Some(past) = s.metrics.take_past()
        && let Some(&(newest, _)) = s.recent.last()
    {
        let steps = past.points.get("").map(Vec::as_slice).unwrap_or_default();
        for [begun, average, ..] in steps.iter().rev() {
            let then = *begun as i64 + past.step_ms / 2;
            let first = s.recent[0].0;
            if first - then > GAP || newest - first > RECENT {
                break;
            }
            // Of what was seen here there are more samples already.
            if then < first {
                s.recent.insert(0, (then, *average as f32));
                new = true;
            }
        }
    }
    new
}

/// Whether a list that says how long ago something was, of changes or of crashes, is due to be written again.
fn age(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    const TELL: [Metric; 2] = [Metric::AtmosChanges, Metric::DiagnosticsCrashes];
    if TELL.iter().all(|&metric| s.metrics.get(metric).rows.is_empty()) {
        return false;
    }
    let due = clock >= s.aged + AGES;
    if due {
        s.aged = clock;
        // It is kept as it was made until something else is read.
        s.made.borrow_mut().retain(|metric, _| !TELL.contains(metric));
    }
    s.alarm.wake_after(tx, Duration::from_secs_f64(s.aged + AGES - clock));
    due
}

/// Keeps what the next start needs: the size of the text, the corners, and the theme.
fn remember(s: &mut AppState) {
    if let Some(size) = s.metrics.number(Metric::AppearanceTextSize) {
        s.prefs.remember_text_size(size);
    }
    if let Some(px) = s.metrics.number(Metric::WindowsRounding) {
        s.prefs.remember_rounding(px);
    }
    let colors = s.metrics.table::<AppearanceColorsRow>();
    if !colors.is_empty() {
        let used = |name: &str| matches!(name, "background" | "foreground" | "accent");
        s.prefs.remember_colors(colors.into_iter().filter(|c| used(&c.name)).map(|c| (c.name, c.value)).collect());
    }
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime};
    use serde_json::json;

    use super::*;
    use crate::Hub;
    use crate::metrics::Reading;

    /// What had a placeholder is there as soon as it is read, and so is a row that wasn't there before.
    #[test]
    fn what_is_read_does_not_fade_in() {
        for frames in [1, 8, 30] {
            let state = AppState { active_hub: Hub::Displays, ..AppState::default() };
            let mut rt = Runtime::new(state, crate::view, (1040.0, 900.0), Env::new(true, 1.0));
            rt.poll = Some(poll);
            // An app that has been open for a while opens the page.
            rt.state.open(Hub::Sound);
            rt.invalidate();
            (0..60).for_each(|_| {
                rt.frame(1.0 / 60.0);
            });
            rt.state.open(Hub::Displays);
            rt.invalidate();
            (0..frames).for_each(|_| {
                rt.frame(1.0 / 60.0);
            });
            let display = |name: &str, title: &str| {
                json!({
                    "name": name, "title": title, "on": true, "mode": "1x1@60", "modes": "1x1@60",
                    "scale": 1, "scales": "1", "rotation": "0", "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
                })
            };
            let arrive = |rt: &mut Runtime<AppState>, rows: Vec<serde_json::Value>| {
                let reading = Reading { state: State::Ok, at: 1, rows, ..Reading::default() };
                rt.state.metrics.arrives(Metric::DisplaysConnected, reading);
                rt.frame(1.0 / 60.0);
                rt.frame(1.0 / 60.0);
            };
            let seen = |rt: &Runtime<AppState>, title: &str| {
                let all = rt.elements();
                let of = all.iter().filter(|e| e.text.as_deref() == Some(title) && e.path.ends_with(" label"));
                of.map(|e| e.opacity).next().unwrap_or_else(|| panic!("no {title}"))
            };
            let (first, second) = (display("eDP-1", "Built-in display"), display("DP-1", "Dell"));
            // The list is made of this, too, and waits for both.
            rt.state.metrics.put(Metric::DisplaysLight, Reading { state: State::Ok, ..Reading::default() });
            arrive(&mut rt, vec![first.clone()]);
            assert!(seen(&rt, "Built-in display") > 0.99, "after {frames} frames");
            (0..30).for_each(|_| {
                rt.frame(1.0 / 60.0);
            });
            arrive(&mut rt, vec![first, second]);
            assert!(seen(&rt, "Built-in display") > 0.99);
            // Rows make room for a new one at once, so it is there at once too.
            assert!(seen(&rt, "Dell") > 0.99, "after {frames} frames");
        }
    }
}

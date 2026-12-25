//! The row of a setting or a reading.

use rune::tok::space;
use rune::{El, el, row};

use super::buttons::{press, shows};
use super::sections::avatar;
use crate::metrics::{Kind, Metric, Offered, Reading, State, Value, Work};
use crate::pages::{self, Button, Count, Does, Item, Run, While};
use crate::state::{AppState, Lever};
use crate::theme::laid;
use crate::ui::kit::{
    Pressed, Progress, Ui, Weight, absent_row, button, copied_row, copied_value, faint, folder_row, level_row,
    list_row, picker, safe, said_width, segmented, sentence, setting_row, side_by_side, skeleton, skeleton_row, slider,
    still_slider, switch_row, typed_value, value_box, value_row, value_text, words_row,
};

/// A menu in place of a button, for what has to be chosen before it is done.
pub(super) fn chosen_first(u: &Ui, key: &str, run: &pages::Run, (arg, all, called): pages::Each) -> El {
    let options: Vec<_> = all.iter().map(|value| Offered::new(*value, called(value))).collect();
    let (call, asks, title) = (run.call(), run.asks, run.label);
    let does = move |s: &mut AppState, value: &str| {
        let call = call.clone().with(arg, value);
        match asks {
            Some(asks) => s.wants_file = Some((title.into(), asks, call)),
            None => s.run(&call),
        }
    };
    u.needs_service(&safe(&format!("{key}-trigger")), picker(u, key, run.label, &options, run.button, does))
}

/// How much there is for a button to do, which leads to the list of it. Nothing where that can't be told: the
/// page with the list says why.
pub(super) fn counted(u: &Ui, key: &str, (table, says): Count) -> Option<El> {
    if u.reading(table) {
        return Some(skeleton(u.p, "reading", 72.0, 12.0));
    }
    let now = u.s.metrics.get(table);
    let known = matches!(now.state, State::Ok | State::Stale);
    if !known {
        return None;
    }
    let told = says(now.rows.len());
    let Some(home) = pages::home_of(table).filter(|home| !now.rows.is_empty() && home.hub != u.s.active_hub) else {
        return Some(value_box(value_text(u, key, (&told, ""), true, "")));
    };
    let own = safe(&format!("{key} count"));
    let button = button(u.p, &own, &told, Weight::Quiet, true).label(format!("Show {told}"));
    // The room to press around it isn't between it and the button that it belongs to.
    Some(button.mr(-u.p.quiet_reach()).pressed(shows(own, home, String::new())))
}

// Settings

/// What a reading says about itself when it isn't simply there.
pub fn remark(now: &Reading) -> Option<String> {
    let reason = now.reason.as_deref().unwrap_or("the Atmos service gave no reason");
    match now.state {
        State::Ok => None,
        // Shown only without atmosd: else something still holds its place. A banner over the page tells why.
        State::Pending => Some("Couldn't be read".into()),
        // Without a reason of its own it is atmosd that is gone, which is told once, over the page.
        State::Stale => now.reason.as_ref().map(|reason| sentence(&format!("Not updating: {reason}"))),
        State::Unavailable => Some(pages::absent(reason)),
        State::Denied => Some(sentence(&format!("Atmos may not read this: {reason}"))),
        State::Failed => Some(sentence(&format!("Couldn't be read: {reason}"))),
    }
}

/// What a reading says about itself in place of a list, or above one that is old. No label in front of it
/// says what it is about. Nor does it repeat why, if a button of the page, such as the one that reads the
/// list again, has just told.
pub(super) fn list_remark(s: &AppState, now: &Reading) -> Option<String> {
    let what = match now.state {
        State::Failed => "This list couldn't be read",
        State::Pending => return Some("This list couldn't be read.".into()),
        State::Stale if now.reason.is_some() => "This list may be out of date",
        _ => return remark(now),
    };
    let reason = now.reason.as_deref().unwrap_or("the Atmos service gave no reason");
    let mut items = pages::of(s.active_hub).iter().flat_map(|section| section.items);
    let told = items.any(|item| {
        let Item::Run(run) = item else { return false };
        matches!(s.metrics.work(run.button().key().as_ref()), Some(Work::Failed(why)) if why == reason)
    });
    Some(if told { format!("{what}.") } else { sentence(&format!("{what}: {reason}")) })
}

/// A reading with the buttons that change it, as far as there are any now.
pub(super) fn reading(u: &Ui, metric: Metric, label: &str, hint: &str, runs: &'static [(While, Run)]) -> El {
    let (s, p, key) = (u.s, u.p, metric.name());
    let now = s.metrics.get(metric);
    let mut offered = pages::offered(runs, now).peekable();
    if u.reading(metric) || offered.peek().is_none() && s.metrics.value(metric).is_none() {
        return setting(u, metric, label, hint);
    }
    // Of all buttons: one that has done its work may be gone.
    let progress = Progress::of(u, runs.iter().map(|(_, run)| run.call().key()));
    let remark = remark(now);
    let hint = remark.as_deref().unwrap_or(hint);
    let mut control = row().key("control").gap(space::S3).center_y().min_w(0.0).shrink().instant_changes();
    let mut unseen = None;
    if metric == Metric::AccountsPicture {
        let (picture, hidden) = avatar(u);
        control = control.child(picture);
        unseen = (hidden && remark.is_none()).then_some("No preview for this picture.");
    } else if let Some(value) = s.metrics.value(metric) {
        let value = value_text(u, key, (&pages::write_with_time(s, metric, value), ""), true, "");
        control = control.child(value_box(value).max_w(260.0));
    }
    let hint = unseen.unwrap_or(hint);
    let buttons = offered.map(|run| {
        let button = run.button();
        press(u, &format!("{} button", button.key()), run.label, &button, Weight::Plain)
            .description(progress.about(hint))
    });
    let row = setting_row(p, key, label, hint, &progress, control.children(buttons));
    let alert = metric == Metric::SystemRestartNeeded && s.metrics.text(metric).is_some_and(|text| text != "No");
    if alert { row.fill(p.warn_dot.alpha(0.12)) } else { row }
}

/// A setting whose service isn't running, with what starts that.
pub(super) fn stopped_row(u: &Ui, key: &str, label: &str, reason: &str) -> Option<El> {
    let button = pages::starts(reason)?;
    let progress = Progress::of(u, [button.key()]);
    let hint = format!("{} Asks for your password.", sentence(&pages::capital(reason)));
    let control = press(u, &format!("{key} start"), label, &button, Weight::Plain).description(progress.about(&hint));
    Some(setting_row(u.p, key, label, &hint, &progress, control))
}

/// A setting with the control for its kind, or its value when it can't be changed.
pub fn setting(u: &Ui, metric: Metric, label: &str, hint: &str) -> El {
    let (s, p, key) = (u.s, u.p, metric.name());
    let below = pages::is_a_list(metric);
    let hint = pages::told_here(s, metric).unwrap_or(hint);
    if u.reading(metric) {
        return match below {
            true => list_row(u, metric, label, None),
            false if pages::is_folder(metric) => {
                folder_row(u, key, label, None, &Progress::default(), el().key("none"))
            }
            false => skeleton_row(u, metric, label, hint),
        };
    }
    // Several that lack the same have one line instead. This one keeps what it is for, and its height.
    if let Some(why) = pages::lacks(s, metric) {
        return value_row(u, key, label, hint, &pages::absent(why), false);
    }
    let now = s.metrics.get(metric);
    let progress = Progress::of(u, [key]);
    let remark = remark(now);
    let Some(value) = s.metrics.value(metric).cloned() else {
        // It has a temperature only while it is on, and is as high without one, so that nothing moves.
        if metric == Metric::DisplaysNightLightTemperature && now.state == State::Unavailable {
            match (pages::waits_for(s, metric), s.metrics.flag(Metric::DisplaysNightLight)) {
                (Some(first), _) => return value_row(u, key, label, first, "Off", false),
                // It was just switched on.
                (None, Some(true)) => return skeleton_row(u, metric, label, hint),
                (None, _) => {}
            }
        }
        let stopped = now.reason.as_ref().filter(|_| now.state == State::Unavailable);
        if let Some(row) = stopped.and_then(|reason| stopped_row(u, key, label, reason)) {
            return row;
        }
        let remark = remark.unwrap_or_else(|| "The Atmos service sent no value".into());
        // What it would do is of no use then, and would take the room of why it can't.
        return absent_row(u, key, label, &remark);
    };
    // An old value is shown, and said to be old.
    let hint = remark.as_deref().unwrap_or(hint);
    // Whether to collect is atmosd's own switch, not a setting of the machine.
    if !metric.writable() && metric != Metric::HistoryCollecting {
        let said = pages::write(metric, &value);
        if below && !said.is_empty() && remark.is_none() {
            return list_row(u, metric, label, Some(&said));
        }
        if pages::is_of_use_elsewhere(metric) && !said.is_empty() {
            return copied_row(u, key, label, hint, &said);
        }
        let hint = pages::moot(s, metric).filter(|_| remark.is_none()).unwrap_or(hint);
        return value_row(u, key, label, hint, &said, true);
    }
    match (metric.kind(), &value) {
        (Kind::Toggle, Value::Flag(on)) => {
            let on = *on;
            let hint = pages::moot(s, metric).filter(|_| remark.is_none()).unwrap_or(hint);
            switch_row(u, key, label, hint, &progress, on, move |s: &mut AppState| {
                s.metrics.set(metric, Value::Flag(!on))
            })
        }
        (Kind::Level, Value::Number(v)) => {
            let lever = Lever::from(metric);
            let shown = s.moved(&lever).unwrap_or(*v);
            let held = s.drag.as_ref().is_some_and(|(of, _)| *of == lever);
            let said = pages::write(metric, &Value::Number(shown));
            // What was wrong with the value or its last change matters more.
            let waits = pages::waits_for(s, metric).filter(|_| remark.is_none() && !held);
            let moot = pages::moot(s, metric).filter(|_| remark.is_none() && !held);
            let hint = waits.or(moot).unwrap_or(hint);
            let rests = pages::rests(s, metric);
            let width = u.slider_width();
            let control = if waits.is_some() {
                still_slider(p, width, &lever, label, shown, &said)
            } else {
                slider(p, width, lever.clone(), label, shown, &said, (held, rests.is_some()))
            };
            // It says itself what its value is, and has a key for typing it.
            let (about, own) = (label.to_string(), lever.clone());
            let value = if waits.is_some() {
                value_text(u, key, (&said, ""), true, "")
            } else {
                typed_value(u, key, &said).pressed(move |s: &mut AppState| s.ask_value(&lever, &about))
            };
            let value = value_box(value.a11y_hidden()).w(said_width(metric)).min_w(said_width(metric));
            // The color says it to those who see it.
            let spoken = [hint, rests.unwrap_or_default()].join(" ");
            let control = control.description(progress.about(spoken.trim()));
            let control = row().key("control").gap(space::S3).center_y().child(control).child(value);
            let control = if waits.is_some() { faint(control) } else { u.needs_service(key, control) };
            let progress = progress.beside(u, width + space::S3 + said_width(metric));
            let row = setting_row(p, key, label, hint, &progress, control);
            if waits.is_some() { row } else { level_row(u, key, &own, label, shown, row) }
        }
        (Kind::Choice, Value::Text(now)) => {
            let options = s.options(metric);
            // Set elsewhere, such as to another layout that Hyprland has.
            let other = metric.options().is_some() && remark.is_none() && !options.iter().any(|o| o.value == *now);
            let other = other.then(|| format!("Set to “{now}” outside Atmos."));
            let moot = pages::moot(s, metric).filter(|_| remark.is_none());
            let hint = other.as_deref().or(moot).unwrap_or(hint);
            let choose = move |s: &mut AppState, value: &str| s.pick(metric, value);
            let control = if side_by_side(u, metric, &options) {
                // As on the card, or the chosen one would sink into it where the row is marked.
                segmented(p, key, label, &options, now, u.control_width(), choose)
                    .fill(laid(p.t.control_track, p.t.card))
            } else {
                picker(u, key, label, &options, now, choose)
            };
            let control = u.needs_service(key, control.description(progress.about(hint)));
            let progress = progress.beside(u, u.control_width());
            setting_row(p, key, label, hint, &progress, control)
        }
        (_, value) => {
            let change = Button {
                label: "Change".into(),
                does: Does::Edit(metric),
                confirm: None,
                tells: String::new(),
                of: "",
                title: None,
                fields: Vec::new(),
                asks: None,
                danger: false,
            };
            let said = pages::write(metric, value);
            let control = row().key("control").gap(space::S3).center_y().min_w(0.0).shrink().instant_changes();
            let button = |progress: &Progress| {
                press(u, &format!("{key} button"), label, &change, Weight::Plain).description(progress.about(hint))
            };
            // Why it may be out of date takes the place of the path.
            if let Some((open, about)) = pages::opens(metric).filter(|_| remark.is_none()) {
                let progress = Progress::of(u, [key, open.key().as_ref()]);
                let open = press(u, &format!("{key} open"), about, &open, Weight::Plain);
                let control = control.child(open.description(progress.about(hint))).child(button(&progress));
                let row = folder_row(u, key, label, Some(&said), &progress, control);
                return copied_value(u, key, "Copy path", s.metrics.text(metric).unwrap_or(&said), row);
            }
            let value = value_box(value_text(u, key, (&said, ""), true, "")).max_w(260.0);
            let control = control.child(value).child(button(&progress));
            copied_value(u, key, "Copy value", &said, words_row(p, key, label, hint, &progress, control))
        }
    }
}

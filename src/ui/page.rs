//! Draws a page from its data in [`crate::pages`].

use std::borrow::Cow;
use std::cmp::Ordering;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use rune::tok::space;
use rune::{El, Key, KeyEvent, ScrollSpec, Shadow, Side, Transition, Tx, col, el, icon, row, text};

use crate::hub::Hub;
use crate::live::with_results;
use crate::metrics::{Call, Kind, Metric, Offered, Reading, State, Value, Work};
use crate::pages::{self, Button, Columns, Count, Does, Drawing, Entry, Heads, Item, List, Mark, Run, Section, While};
use crate::prefs::Room;
use crate::state::{AppState, Dialog, Lever, Step, Target, page_key};
use crate::theme::{Paint, laid, radius, type_};
use crate::ui::kit::{
    self, CONTROL, COPY_EDGE, Editing, ICON, ICON_GAP, LOW_ROW, Moving, NAME, Pressed, Progress, ROW_PAD, Rest, Ringed,
    SWITCH, TALL_ROW, TIP_DELAY, Ui, Weight, absent_row, app_icon, badge, block, button, by_keys, change_within,
    code_within, copied_row, copied_value, copy_button, faint, field, find_box, folder_row, folder_within, good_row,
    heard, icon_badge, item_row, key_cap, level_row, list_row, makes_way, marked, maybe_nothing, meter, no_match,
    note_row, nothing, parts_within, passage, path_within, picker, problem_row, rows, rows_between, safe, said_width,
    segmented, sentence, separator, setting_row, shortcuts, side_by_side, skeleton, skeleton_cards, skeleton_items,
    skeleton_row, slider, still_slider, switch_row, switchable, tipped, together, toggle_switch, typed_value, unused,
    value_box, value_row, value_text, value_within, with_scroll_bar, words_row,
};
use crate::ui::{BAR, LANDING, charts, drawings, icons};

/// The most that a page takes of a wide window, and the one with the charts.
pub const PAGE: f32 = 720.0;
pub const WIDE: f32 = 1104.0;

/// Keyed by hub, so each one opens at its top.
pub fn page(u: &Ui) -> El {
    let hub = u.s.active_hub;
    u.s.looked_at.replace(looked_at(u));
    let sections = pages::of(hub).iter().enumerate().filter_map(|(i, s)| section(u, i, s));
    let body =
        col().key(format!("hub-{}", hub.slug())).w_full().gap(space::S6).child(header(u, hub)).children(sections);
    let key = page_key(hub);
    let scrolled = col()
        .focus_return(LANDING)
        // One page is there where the last was. Faded, both could be seen through each other.
        .transition(Transition::none())
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(16.0)
        .scroll_margin(60.0)
        // What comes and goes above doesn't move what is read. For what is pressed, see `steady_page`.
        .scroll_anchor()
        .on_scroll_offset({
            let (scrolled, height, stirred) = (u.s.scrolled.clone(), u.s.page_height.clone(), u.s.stirred.clone());
            move |at| {
                let [had, end] = scrolled.replace([at.offset[1], at.max[1]]);
                // Another page, or one that has grown, isn't scrolled by anybody.
                if (had - at.offset[1]).abs() > 1.0 && end == at.max[1] {
                    stirred.set(Some(Instant::now()));
                }
                height.set(at.viewport[1]);
            }
        })
        .child(
            col()
                .key("page-gutter")
                .w_full()
                .px(space::S6)
                .pt(space::S6)
                .pb(40.0)
                .items_center()
                .child(col().key("page").w_full().max_w(if u.page > PAGE { WIDE } else { PAGE }).child(body)),
        );
    // The bar has the gutter to itself.
    with_scroll_bar(u, &format!("{key}-scroll-area"), &key, "page-gutter", scrolled).grow(1.0)
}

fn header(u: &Ui, hub: Hub) -> El {
    let p = u.p;
    col()
        .key("page-header")
        .gap(space::S1)
        .px(space::S1)
        .child(text(hub.label()).key("title").role("heading").level(1).font(type_::DISPLAY).color(p.t.text))
        .child(text(together(hub.description())).key("subtitle").font(type_::BODY).color(p.t.text_secondary).wrap())
}

/// Nothing where its lists have nothing to show.
fn section(u: &Ui, i: usize, section: &'static Section) -> Option<El> {
    let missing = missing(u, section);
    let mut shown: Vec<El> = Vec::new();
    // Rows gather in a card until something is drawn on the page itself.
    let mut gathered: Vec<El> = Vec::new();
    let mut charted: Vec<El> = Vec::new();
    let mut aside = None;
    let close = |shown: &mut Vec<El>, gathered: &mut Vec<El>| {
        if !gathered.is_empty() {
            let n = shown.len();
            let lines = u.lines.take();
            shown.push(rows_between(u.p, std::mem::take(gathered), &lines).key(format!("card-{n}")));
        }
    };
    let mut listed = false;
    let mut carded = false;
    for item in section.items {
        let below = listed;
        listed |= matches!(item, Item::List(_));
        if matches!(item, Item::Draw(pages::Drawing::Span, _)) {
            aside = Some(drawings::span(u));
            continue;
        }
        if matches!(item, Item::Draw(pages::Drawing::Themes, _)) {
            aside = drawings::shades(u);
        }
        if matches!(item, Item::Draw(pages::Drawing::Wellness, _)) {
            gathered.push(wellness_row(u));
            continue;
        }
        if matches!(item, Item::Draw(pages::Drawing::Arrangement, _)) {
            if let Some(arrangement) = drawings::arrangement(u) {
                close(&mut shown, &mut gathered);
                shown.push(arrangement);
            }
            continue;
        }
        let lost =
            |(_, metrics, _): &&(String, Vec<Metric>, String)| matches!(item, Item::Set(m, ..) if metrics.contains(m));
        if let Some((labels, metrics, reason)) = missing.iter().find(lost) {
            // One line for all of them, where the first would be.
            if matches!(item, Item::Set(m, ..) if metrics[0] == *m) {
                // Who searched for one of them is led here.
                let sought = metrics.iter().map(|m| m.name()).find(|name| u.s.sought.as_deref() == Some(name));
                let key = sought.map_or(format!("missing {}", metrics[0].name()), String::from);
                // The title says what all of a section would have been about.
                let other = |item: &&Item| match item {
                    Item::Note(_) => false,
                    // Such as one that tests what isn't there, which says itself what it needs.
                    Item::Run(run) => pages::action_waits_for(u.s, run.action).is_none(),
                    _ => true,
                };
                let all = section.items.iter().filter(other).count();
                let told = match metrics.len() == all {
                    true => match pages::absent(reason) {
                        failed if failed.contains(": ") => sentence(&failed),
                        // As lists say that they are empty.
                        none => none,
                    },
                    false => format!("{labels}: {reason}."),
                };
                let line = stopped_row(u, &key, labels, reason).unwrap_or_else(|| note_row(u.p, &key, &told));
                gathered.push(if sought.is_some() { line.fill(u.p.selected) } else { line });
            }
            continue;
        }
        if matches!(item, Item::Run(run) if pages::is_needless(u.s, run.action))
            || matches!(item, Item::Note(note) if pages::is_idle(u.s, note))
        {
            continue;
        }
        // Charts and displays have a card each, so what is said of all of them stands on the page itself.
        if let Item::Note(note) = item
            && (aside.is_some() || carded)
        {
            close(&mut shown, &mut gathered);
            shown.push(note_row(u.p, &item.key(), note).px(space::S1).py(0.0));
            continue;
        }
        if let Item::Chart(metric, label) = item {
            close(&mut shown, &mut gathered);
            charted.extend(charts::chart(u, *metric, label));
            continue;
        }
        if !charted.is_empty() {
            shown.push(charts::together(u, std::mem::take(&mut charted)));
        }
        if let Item::List(list) = item
            && list.table() == Some(Metric::DisplaysConnected)
        {
            close(&mut shown, &mut gathered);
            shown.extend(cards(u, item, list));
            carded = true;
            continue;
        }
        if let Item::List(list) = item
            && let Some(nothing) = unfilled(u, item, list)
        {
            close(&mut shown, &mut gathered);
            shown.push(nothing);
            continue;
        }
        // Its rows are in the cards of the list then.
        if matches!(item, Item::Set(metric, ..) if pages::is_apart(u.s, *metric)) {
            continue;
        }
        if item.free() {
            // The accents are a drawing that sits in a row.
            if matches!(item, Item::Draw(pages::Drawing::Accents, _)) {
                let sought = u.s.sought.as_deref() == Some(Metric::AppearanceAccent.name());
                let row = drawings::accents(u);
                gathered.push(if sought { row.fill(u.p.selected) } else { row });
                continue;
            }
            close(&mut shown, &mut gathered);
            if let Item::Draw(drawing, _) = item {
                shown.push(drawings::draw(u, *drawing));
            }
        } else {
            let mut rows = row_of(u, item);
            if below && let [_] = rows[..] {
                // The list above it may grow at any time, and has buttons of its own.
                rows = rows
                    .into_iter()
                    .map(|row| {
                        row.on_hover_change(|s: &mut AppState, inside, _| {
                            s.over_row = inside.then_some(item);
                            s.hold_rows();
                        })
                    })
                    .collect();
            }
            gathered.extend(rows);
        }
    }
    close(&mut shown, &mut gathered);
    if !charted.is_empty() {
        shown.push(charts::together(u, charted));
    }
    if shown.is_empty() {
        return None;
    }
    let body = col().key("body").w_full().gap(space::S3).children(shown.into_iter().map(makes_way));
    let body = body.on_hover_change(|s: &mut AppState, inside, _| {
        s.over = inside.then_some(section);
        s.hold_rows();
    });
    let sought = |item: &Item| matches!(item, Item::List(_)) && u.s.sought.as_deref() == Some(item.key().as_str());
    let title = (section.title, section.items.iter().any(sought));
    Some(makes_way(block(u.p, &format!("section-{i}"), title, aside, body)))
}

/// What a list that its page is there for shows without rows, or None if it has some.
fn unfilled(u: &Ui, item: &Item, list: &List) -> Option<El> {
    let (s, hub, how) = (u.s, u.s.active_hub, list.filled?);
    let key = safe(&format!("{} nothing", item.key()));
    if list.metrics.iter().any(|metric| u.reading(*metric)) {
        let had = s.prefs.lists.get(&room_key(hub, &item.key()))?;
        // Where it couldn't be read, a line says why.
        let missing = list.table().is_some_and(|table| s.prefs.missing.contains_key(table.name()));
        return (had.rows == 0 && !missing).then(|| maybe_nothing(u.p, &key));
    }
    let known = list.table().and_then(|table| remark(s.metrics.get(table))).is_none();
    (known && list.entries(s).is_empty()).then(|| nothing(u.p, &key, icons::hub(hub), list.none, how))
}

/// A list with a card for each entry, as each has the same settings as the others.
fn cards(u: &Ui, item: &Item, list: &List) -> Vec<El> {
    let had = u.s.prefs.lists.get(&room_key(u.s.active_hub, &item.key())).copied();
    if list.metrics.iter().any(|metric| u.reading(*metric)) && had.is_none_or(|room| room.rows > 0) {
        return skeleton_cards(u, &item.key(), had);
    }
    let mut all = row_of(u, item);
    let entries = list.entries(u.s);
    if entries.is_empty() {
        // A note.
        return all.into_iter().enumerate().map(|(i, row)| rows(u.p, vec![row]).key(format!("unread-{i}"))).collect();
    }
    let mut out: Vec<El> = Vec::new();
    // From the last, as a remark about all of them may stand before the first.
    for entry in entries.iter().rev() {
        let own = 1 + entry.settings();
        let own = all.split_off(all.len().saturating_sub(own));
        out.push(rows(u.p, own).key(safe(&format!("card {}", entry.key))));
    }
    if !all.is_empty() {
        out.push(rows(u.p, all).key("remark"));
    }
    out.reverse();
    out
}

/// Settings of a section that this machine doesn't have for one and the same reason: their
/// labels, their metrics, and the reason.
fn missing(u: &Ui, section: &Section) -> Vec<(String, Vec<Metric>, String)> {
    let mut all: Vec<(String, Vec<Metric>, String)> = Vec::new();
    for item in section.items {
        let Item::Set(metric, label, _) = item else {
            continue;
        };
        let now = u.s.metrics.get(*metric);
        let reason = match (pages::lacks(u.s, *metric), now.state, &now.reason) {
            (Some(lacks), ..) => lacks,
            (None, State::Unavailable, Some(reason)) => reason,
            _ => continue,
        };
        match all.iter_mut().find(|(.., had)| had == reason) {
            Some((labels, metrics, _)) => {
                *labels += &format!(", {}", kit::mid_sentence(label));
                metrics.push(*metric);
            }
            None => all.push((label.to_string(), vec![*metric], reason.to_string())),
        }
    }
    all.retain(|(_, metrics, _)| metrics.len() > 1);
    all
}

fn row_of(u: &Ui, item: &Item) -> Vec<El> {
    // For a list it is the title above it that is marked, not whatever happens to come first.
    let marked = !matches!(item, Item::List(_)) && u.s.sought.as_deref() == Some(item.key().as_str());
    let mut rows = match item {
        Item::Set(metric, label, hint) => vec![setting(u, *metric, label, hint)],
        Item::With(metric, label, hint, runs) => vec![reading(u, *metric, label, hint, runs)],
        Item::Run(run) => {
            let (button, hint) = pages::instead(u.s, run.action)
                .unwrap_or_else(|| (run.button(), pages::action_waits_for(u.s, run.action).unwrap_or(run.hint)));
            let progress = Progress::of(u, [button.key()]);
            let control = match run.each {
                Some(each) => chosen_first(u, &item.key(), run, each),
                None => press(u, &format!("{} button", item.key()), run.label, &button, Weight::Plain),
            };
            let control = control.description(progress.about(hint));
            let control = match run.count.and_then(|count| counted(u, &item.key(), count)) {
                Some(count) => row().key("control").gap(space::S3).center_y().child(count).child(control),
                None => control,
            };
            vec![setting_row(u.p, &safe(&item.key()), run.label, hint, &progress, control)]
        }
        Item::List(list) => entries(u, &item.key(), list),
        Item::Link(hub) => vec![link_row(u, *hub)],
        Item::Note(note) => vec![note_row(u.p, &item.key(), note)],
        Item::Chart(..) | Item::Draw(..) => Vec::new(),
    };
    if marked && !rows.is_empty() {
        let first = rows.remove(0);
        rows.insert(0, first.fill(u.p.selected));
    }
    rows
}

/// A menu in place of a button, for what has to be chosen before it is done.
fn chosen_first(u: &Ui, key: &str, run: &pages::Run, (arg, all, called): pages::Each) -> El {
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
fn counted(u: &Ui, key: &str, (table, says): Count) -> Option<El> {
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
fn list_remark(s: &AppState, now: &Reading) -> Option<String> {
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

/// The picture of the account, with somebody in its place while there is none that can be drawn. And whether there
/// is one that can't.
fn avatar(u: &Ui) -> (El, bool) {
    const SIZE: f32 = 36.0;
    let path = u.s.metrics.text(Metric::AccountsPicture);
    let image = path.and_then(|path| u.s.pictures.borrow_mut().of(path.as_ref()));
    let circle = row().key("picture").size(SIZE, SIZE).center().radius(SIZE / 2.0);
    let drawn = match image.as_ref().filter(|image| image.is_ready()) {
        // Without a line around it, one with a pale edge would run into the card.
        Some(image) => circle
            .role("image")
            .label("Your picture")
            .pixels_fit(image.pixels(), rune::SurfaceFit::Fill)
            .border(u.p.hair, u.p.t.card_border),
        None => circle
            .fill(u.p.t.control_track)
            .child(icon(&icons::ACCOUNTS, 18.0).key("nobody").color(u.p.t.text_secondary))
            .a11y_hidden(),
    };
    (drawn, path.is_some() && image.is_none())
}

/// A reading with the buttons that change it, as far as there are any now.
fn reading(u: &Ui, metric: Metric, label: &str, hint: &str, runs: &'static [(While, Run)]) -> El {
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
fn stopped_row(u: &Ui, key: &str, label: &str, reason: &str) -> Option<El> {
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

/// A button that does something at once, or asks first.
fn press(u: &Ui, key: &str, about: &str, b: &Button, weight: Weight) -> El {
    let busy = matches!(u.s.metrics.work(&b.key()), Some(Work::Busy));
    // Those of a page are mostly called by what they do: "Scan for networks" with "Scan" on its button. In a list
    // the name is that of a thing, and an app may be called Open Office.
    let ours = !matches!(weight, Weight::Quiet);
    let says_it = |about: &str| {
        about.strip_prefix(&*b.label).is_some_and(|rest| rest.is_empty() || ours && rest.starts_with(' '))
    };
    let spoken = if says_it(about) { about.to_string() } else { format!("{}: {about}", b.label) };
    let own = safe(key);
    let copied = u.s.copied.as_ref().is_some_and(|(of, _)| *of == own);
    let (b, about) = (b.clone(), about.to_string());
    let (label, spoken) = if copied { ("Copied".to_string(), "Copied".into()) } else { (b.label.clone(), spoken) };
    let can = can_press(u.s, &b);
    let needs = !matches!(b.does, Does::Copy(_) | Does::Ignore(_));
    if !can {
        let button = button(u.p, &own, &label, weight, false).label(spoken);
        return if u.s.alone() { u.served(&own, button) } else { button };
    }
    let button = button(u.p, &own, &label, weight, !busy).focusable(true).label(spoken);
    let button = if needs { u.served(&own, button) } else { button };
    let does = pressing(own, about, b);
    button.pressed_tx(move |s: &mut AppState, tx: &mut Tx| {
        // It keeps the focus, for when what it started is done.
        if !busy {
            does(s, tx);
        }
    })
}

/// Whether what a button does can be done now.
fn can_press(s: &AppState, b: &Button) -> bool {
    match &b.does {
        Does::Run(call) => !s.alone() && pages::action_waits_for(s, call.action).is_none(),
        Does::Set(..) | Does::Edit(_) => !s.alone(),
        Does::Copy(_) | Does::Ignore(_) => true,
    }
}

/// The key of the button that opens the menu of a row.
fn more_key(row: &str) -> String {
    safe(&format!("{row} more"))
}

/// What the buttons of an entry do, for the menu of its row, in the order that they stand there, and then what only
/// the menu has. What copies has its own line there.
fn acts(u: &Ui, key: &str, entry: &Entry) -> Vec<kit::Act> {
    let buttons =
        entry.buttons.iter().chain(&entry.asides).enumerate().filter(|(_, b)| !matches!(b.does, Does::Copy(_)));
    let act = |(i, b): (usize, &Button)| {
        let busy = matches!(u.s.metrics.work(&b.key()), Some(Work::Busy));
        // What has no button of its own is done with that of the menu.
        let own = if i < entry.buttons.len() { format!("{key} button {i}") } else { more_key(key) };
        let own = safe(&own);
        let does = pressing(own.clone(), entry.name(), b.clone());
        kit::Act { does: b.label.clone(), danger: b.danger, can: can_press(u.s, b) && !busy, own, run: Rc::new(does) }
    };
    let show = entry.leads.clone().map(|(home, sought)| {
        let own = safe(&format!("{key} show"));
        let does = shows(own.clone(), home, sought);
        kit::Act { does: SHOW.into(), can: true, danger: false, own, run: Rc::new(move |s, _| does(s)) }
    });
    let mut acts: Vec<_> = buttons.map(act).collect();
    let shown = entry.buttons.iter().filter(|b| !matches!(b.does, Does::Copy(_))).count();
    acts.splice(shown..shown, show);
    acts
}

/// What happens when the button `own` is pressed, which belongs to `about`.
fn pressing(own: String, about: String, b: Button) -> impl Fn(&mut AppState, &mut Tx) {
    move |s, tx| {
        s.note_focus(Some(&own));
        if let (Does::Run(call), Some(asks)) = (&b.does, b.asks) {
            return s.with_file(&about, asks, call.clone(), tx);
        }
        if let Does::Edit(metric) = b.does {
            return match pages::is_folder(metric) {
                true => s.choose_folder(metric, &about, tx),
                false => s.ask_text(metric, &about),
            };
        }
        if let Does::Copy(what) = b.does {
            tx.copy(what);
            s.copied = Some((own.clone(), None));
            return;
        }
        if b.confirm.is_none() && b.fields.is_empty() {
            return match &b.does {
                Does::Run(call) => s.run(call),
                Does::Set(metric, value) => s.set_here(*metric, value.clone()),
                Does::Ignore(problem) => s.ignore(problem),
                // These are done already.
                Does::Edit(_) | Does::Copy(_) => {}
            };
        }
        ask_first(s, &about, &b);
    }
}

/// Opens the dialog of a button, which belongs to `about`.
fn ask_first(s: &mut AppState, about: &str, b: &Button) {
    s.ask(Dialog {
        title: match &b.title {
            Some(title) => title.clone(),
            None => {
                let words = [b.label.as_str(), b.of, about].into_iter().filter(|part| !part.is_empty());
                words.collect::<Vec<_>>().join(" ") + if b.confirm.is_some() { "?" } else { "" }
            }
        },
        body: b.confirm.clone().unwrap_or_else(|| b.tells.clone()),
        fields: b.fields.clone(),
        button: b.label.clone(),
        danger: b.danger,
        target: match &b.does {
            Does::Run(call) => Target::Run(call.clone()),
            Does::Set(metric, _) => Target::Set(*metric),
            // These never ask here.
            Does::Edit(_) | Does::Ignore(_) | Does::Copy(_) => return,
        },
        step: Step::Asking,
    });
}

/// A row that opens another page.
pub fn link_row(u: &Ui, hub: Hub) -> El {
    link_row_by(u, hub, |icon| icon)
}

/// One whose icon does something, too.
pub fn link_row_by(u: &Ui, hub: Hub, does: impl FnOnce(El) -> El) -> El {
    leading_row(u, hub, does(icon_badge(u.p, icons::hub(hub), false)), hub.label(), hub.description())
}

/// Whether anything needs attention. It leads to where that is told.
pub fn wellness_row(u: &Ui) -> El {
    let p = u.p;
    let (wrong, what, which) = pages::wellness(u.s);
    let (glyph, color, fill) = match wrong {
        Some(true) => (&icons::ALERT, p.danger, p.danger.alpha(0.12)),
        Some(false) => (&icons::CHECK, p.ok, p.ok.alpha(0.12)),
        None => (icons::hub(Hub::Sentinel), p.t.text_secondary, p.t.control_track),
    };
    leading_row(u, Hub::Sentinel, badge(p, glyph, color, fill), &what, &which)
}

fn leading_row(u: &Ui, hub: Hub, badge: El, label: &str, hint: &str) -> El {
    let p = u.p;
    let key = format!("open-{}", hub.slug());
    row()
        .key(key.clone())
        .w_full()
        .min_h(TALL_ROW)
        .px(ROW_PAD)
        .py(space::S2)
        .gap(space::S3)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(label)
        .description(hint)
        .focusable(true)
        .ringed(p, &key)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed(move |s: &mut AppState| s.lead(&pages::Found::page(hub), &key))
        .child(badge)
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                // The button says both.
                .a11y_hidden()
                .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
                // It wraps, as what is said about a setting does. What Hyprland complains about can be very long.
                .child(
                    text(together(hint)).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap().max_lines(3),
                ),
        )
        .child(icon(&icons::CHEVRON, 16.0).key("chevron").color(p.text_tertiary).a11y_hidden())
}

// Lists

/// What the room of a list is remembered by. Pages show different rows of the same table.
pub fn room_key(hub: Hub, key: &str) -> String {
    format!("{} {key}", hub.slug())
}

type Measure = Box<dyn Fn(&AppState) -> Room>;

/// The lists of a page that have to be read, the themes and wallpapers included: what their room is remembered
/// by, their table, and the room they take.
pub fn lists(hub: Hub) -> impl Iterator<Item = (String, Metric, Measure)> {
    pages::of(hub).iter().flat_map(|section| section.items).filter_map(move |item| match item {
        Item::List(list) => {
            Some((room_key(hub, &item.key()), list.table()?, Box::new(|s: &_| room(s, list)) as Measure))
        }
        Item::Draw(drawing @ (Drawing::Themes | Drawing::Wallpapers | Drawing::IconSets), _) => {
            let table = match drawing {
                Drawing::Themes => Metric::AppearanceThemes,
                Drawing::IconSets => Metric::AppearanceIconSets,
                _ => Metric::AppearanceWallpapers,
            };
            let count = move |s: &AppState| Room { rows: s.metrics.get(table).rows.len(), height: 0.0, low: 0 };
            Some((table.name().into(), table, Box::new(count)))
        }
        _ => None,
    })
}

/// How many rows of a list show before "Show more".
const FIRST: usize = 20;

/// How many rows are in sight at least below the search of a list that is gone to.
const RESULTS: usize = 6;

/// The room a list takes with nothing searched for and nothing more shown.
fn room(s: &AppState, list: &List) -> Room {
    let all = list.entries(s);
    if all.is_empty() && is_moot(s, list) {
        return Room::NONE;
    }
    let searched = list.find.is_some() && all.len() > pages::SEARCHED;
    let all = pages::gathered(all.iter().collect());
    let shown = if all.len() <= FIRST + 2 { all.len() } else { FIRST };
    /// The line between two rows of an entry. It is thinner on some screens, which matters little.
    const HAIR: f32 = 1.0;
    // Those that take measuring are as high as two lines, or a little higher.
    let mut heights: Vec<f32> = all[..shown].iter().map(|entry| height(entry, HAIR).unwrap_or(TALL_ROW)).collect();
    let low = heights.iter().enumerate().filter(|(_, height)| **height <= LOW_ROW).fold(0, |low, (i, _)| low | 1 << i);
    if searched {
        heights.push(FIND);
    }
    if shown < all.len() {
        heights.push(CONTROL + 2.0 * space::S1);
    }
    Room { rows: heights.len(), height: heights.iter().sum(), low }
}

fn is_moot(s: &AppState, list: &List) -> bool {
    list.table().is_some_and(|table| pages::is_moot(s, table))
}

fn entries(u: &Ui, key: &str, list: &List) -> Vec<El> {
    let (s, p) = (u.s, u.p);
    let mut out = Vec::new();
    // With only some of what it is made of it would say one thing first, and another right after.
    let reads = list.metrics.iter().any(|metric| u.reading(*metric));
    let all = if reads { Default::default() } else { s.steadied(key, list.entries(s)) };
    let now = list.table().map(|table| s.metrics.get(table));
    if reads {
        let room = s.prefs.lists.get(&room_key(s.active_hub, key)).copied();
        if room == Some(Room::NONE) || is_moot(s, list) {
            return out;
        }
        out.extend(skeleton_items(p, key, list.table().is_some_and(pages::marked), list.find.is_some(), room));
        if let Some(heads) = list.heads.filter(|_| room.is_none_or(|room| room.rows > 0)) {
            // Below the search, which is there if there is one row too many.
            let rows = room.map_or(out.len(), |room| room.rows);
            let above = usize::from(list.find.is_some() && rows > pages::SEARCHED + 1);
            // Where its numbers will be depends on the buttons after them.
            let beside = (!matches!(heads.beside, Columns::Amounts(_))).then(Beside::default);
            out.insert(above, heads_row(u, key, heads, beside, None));
        }
    } else if all.is_empty() && is_moot(s, list) {
        // Also where atmosd says why.
        return out;
    } else if let Some(remark) = now.and_then(|now| list_remark(s, now)) {
        out.push(note_row(p, &safe(key), &remark));
    } else if all.is_empty() {
        let row = if list.well { good_row } else { note_row };
        out.push(row(p, &safe(key), list.none));
    }
    let find = list.find.filter(|_| all.len() > pages::SEARCHED);
    let with = pages::searched_with(s.active_hub, key).filter(|_| !reads);
    let with = with.map(|other| other.entries(s)).unwrap_or_default();
    // The key of the search that looks through this list. A short one has none.
    let search = if find.is_some() { Some(key) } else { list.along.filter(|_| with.len() > pages::SEARCHED) };
    // What was typed before a list became too short to search, or on the way here, finds and marks nothing.
    let typed = search.map_or("", |search| s.typed(search));
    let query = typed.trim().to_lowercase();
    let every: Vec<&Entry> = all.iter().chain(&*with).collect();
    let mut found = pages::sought_in(&every, &query);
    // Those of the other list are drawn with that.
    let hits = found.len();
    found.retain(|entry| all.as_ptr_range().contains(&std::ptr::from_ref(*entry)));
    // What a row that stands for several says doesn't count as one.
    let count = found.len();
    if query.is_empty() {
        found = pages::gathered(found);
    }
    if let Some(what) = find {
        let (leave, clear, typed) = (key.to_string(), key.to_string(), key.to_string());
        let input = field(p, s, key, what, &format!("{what} ({})", every.len()));
        let editing = Editing::of(key, move |s: &mut AppState, tx: &mut Tx| {
            crate::ui::kit::no_blank(s.field(&typed));
            // What is found is there at once, and so is its card.
            tx.instant();
        });
        let input = editing.input(s, input, move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            // Takes back the search, and with nothing left to take back leaves the field.
            match ev.key {
                Key::Escape if s.typed(&leave).is_empty() => tx.blur(),
                Key::Escape => {
                    s.empty_field(&leave);
                    tx.instant();
                }
                Key::Command('f') => s.search_list(Some(&leave)),
                _ => return false,
            }
            true
        });
        let count = (!query.is_empty()).then(|| format!("{hits} of {}", every.len()));
        let clear = move |s: &mut AppState| s.empty_field(&clear);
        let idle = s.typed(key).is_empty() && !s.fields.get(key).is_some_and(|edit| edit.focused);
        let next = s.looked_at.borrow().as_deref() == Some(key);
        let input = if next { input.shortcut_hint("Ctrl+F") } else { input };
        let mut find = find_box(p, &format!("{}-box", safe(key)), s.fields.get(key), input, count, clear.clone());
        if next && idle {
            let caps = ["Ctrl", "F"].map(|key| key_cap(p, key, "").key(key));
            find = find.child(row().key("keys").gap(space::S1).children(caps).a11y_hidden());
        }
        let find = editing.menu(u, s.fields.get(key), find);
        // Who looks for keys mostly wants to know whether they are free.
        let keys = pages::combination(s.typed(key)).filter(|_| list.table() == Some(Metric::KeysShortcuts));
        let none = keys.map_or_else(|| no_match(s.typed(key)), |keys| unused(&keys));
        // Only as it is typed: a list of processes changes all the time.
        let typing = s.fields.get(key).is_some_and(|edit| edit.focused) && !query.is_empty();
        let said = match hits {
            _ if !typing => String::new(),
            0 => none.clone(),
            1 => "1 result".into(),
            n => format!("{n} results"),
        };
        // Nothing to see, only to scroll to. It is never longer than the list.
        let results = found.len().min(RESULTS) as f32 * LOW_ROW;
        let heads = list.heads.map_or(0.0, |_| LOW_ROW);
        let with_results =
            el().key(with_results(&safe(key))).absolute(0.0, 0.0).size(1.0, FIND + heads + results).a11y_hidden();
        let find = row()
            .key(find_key(key))
            .w_full()
            .px(ROW_PAD)
            .py(space::S2)
            .gap(space::S2)
            .radius(p.corner(radius::CONTROL))
            .child(find.shrink().min_w(0.0))
            .child(with_results);
        out.push(find.child(heard(said)));
        if hits == 0 {
            let again = button(p, "clear-search", "Clear search", Weight::Quiet, true).pressed_tx(move |s, tx| {
                clear(s);
                tx.instant();
            });
            // Its words end where those of all rows do.
            let again = again.mr(-p.quiet_reach());
            out.push(note_row(p, "no match", &none).py(space::S2).gap(space::S3).center_y().child(again));
        }
    }
    let shown = s.shown.get(key).copied().unwrap_or(FIRST);
    // One or two more aren't worth a button.
    let shown = if found.len() <= shown.saturating_add(2) { found.len() } else { shown };
    // Of all, so that nothing moves sideways while searching.
    let names = list.heads.map_or([None, None], |heads| heads.beside.names());
    let beside = Beside { typed, names, ..Beside::of(p, &all) };
    let named = |find: &'static str| find.trim_start_matches("Search ");
    let orders = list.table().zip(find).map(|(table, find)| (table, list.orders, named(find)));
    out.extend(list.heads.filter(|_| !found.is_empty()).map(|heads| heads_row(u, key, heads, Some(beside), orders)));
    if all.len() <= pages::SEARCHED || all.iter().any(|entry| entry.moves) {
        out.extend((0..found.len()).flat_map(|i| entry_rows(u, key, &found, i, beside)));
    } else if shown > 0 {
        let rows = long_list(u, key, &found[..shown], beside);
        // These change places every few seconds. On their way there they would lie over each other.
        let restless = matches!(list.table(), Some(Metric::SystemProcesses | Metric::SensorsTemperature));
        out.push(if restless { rows.instant_changes() } else { rows });
    }
    let rest = if shown < found.len() {
        Some(Rest::More(heir(s, key, &found[..shown], &found[shown..])))
    } else {
        (s.shown.contains_key(key) && found.len() > FIRST + 2).then_some(Rest::Fewer)
    };
    // "Show all 209 system services", from "Search system services".
    let searched = list.find.unwrap_or_default().trim_start_matches("Search ").trim_start_matches("your ");
    let what = list.holds.unwrap_or(searched);
    out.extend(rest.map(|which| kit::rest(p, key, count, what, which).py(space::S1)));
    out
}

/// How high the rows of an entry are, lines between them included. None if that takes measuring.
fn height(entry: &Entry, hair: f32) -> Option<f32> {
    if entry.heads {
        return Some(HEADING);
    }
    let reason = entry.alert && entry.value.is_empty() && !entry.detail.is_empty();
    let picks = entry.settings() as f32 * (LOW_ROW + hair);
    (!reason).then_some(picks + if entry.detail.is_empty() { LOW_ROW } else { TALL_ROW })
}

/// How high the heading of a group of rows is, with more room above it than below.
const HEADING: f32 = 40.0;

/// How high the row with the search of a list is.
const FIND: f32 = CONTROL + 2.0 * space::S2;

/// The key of the row with the search of a list.
fn find_key(list: &str) -> String {
    safe(&format!("{list} find"))
}

/// The long list that Ctrl+F searches: the first whose search is in the window, or else the one whose rows
/// are, which begins above it. The view runs again only when one of them comes or goes.
fn looked_at(u: &Ui) -> Option<String> {
    let mut all: Vec<String> = u.s.long_lists().collect();
    if all.len() < 2 {
        return all.pop();
    }
    let places: Vec<_> = all.iter().map(|list| place(u, &find_key(list))).collect();
    let seen = places.iter().position(|place| *place == Some(Ordering::Equal));
    let at = seen.or_else(|| places.iter().rposition(|place| *place == Some(Ordering::Less)));
    Some(all.swap_remove(at.unwrap_or(0)))
}

/// Whether the middle of what has this key is above the part of the page that shows, in it or below it.
fn place(u: &Ui, key: &str) -> Option<Ordering> {
    let [_, above, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, PAGE]);
    u.cx.window_layout_with(key, move |[_, y, _, h]| match y + h / 2.0 - above {
        middle if middle < BAR => Ordering::Less,
        middle if middle < window => Ordering::Equal,
        _ => Ordering::Greater,
    })
}

/// How far beyond the window the rows of a long list are built, so that they are there before they
/// are seen.
const BEYOND: f32 = 600.0;
/// The rows that are built change this many at a time, not with each one scrolled past.
const STEP: usize = 10;

/// Which rows to build of a list that starts at `y` in a window this high. `tops` says where each
/// starts in the list, and where one after the last would.
fn near(tops: &[f32], y: f32, window: f32) -> Range<usize> {
    let count = tops.len() - 1;
    let first = tops.partition_point(|top| *top < -y - BEYOND) / STEP * STEP;
    let last = tops.partition_point(|top| *top < -y + window + BEYOND).next_multiple_of(STEP);
    // With the list out of reach, its nearest rows stay.
    first.min(count - STEP)..last.clamp(STEP, count)
}

/// The rows that may have the focus, which would be lost with its row.
fn held(s: &AppState, list: &str, entries: &[&Entry]) -> Range<usize> {
    /// Tab must find the next row that takes the focus, too.
    const AROUND: usize = 5;
    let key = s.focused.as_deref().unwrap_or_default();
    let within = key.strip_prefix(&safe(list)).and_then(|rest| rest.strip_prefix(' '));
    let has =
        |entry: &&Entry| within?.strip_prefix(&safe(&entry.key)).filter(|rest| rest.starts_with(' ')).map(str::len);
    // Of two names that both begin it, the longer one is meant.
    let found = entries.iter().enumerate().filter_map(|(i, entry)| Some((has(entry)?, i))).min();
    let rows = match found {
        Some((_, i)) => i.saturating_sub(AROUND)..i + AROUND + 1,
        None => s.built.get(list).cloned().unwrap_or(0..0),
    };
    rows.start.min(entries.len())..rows.end.min(entries.len())
}

/// The entries as rows, however many there are. Of more than fit a few screens only those near the
/// window and the focus are built, with room for the others, so the page is as long as ever.
fn long_list(u: &Ui, key: &str, entries: &[&Entry], beside: Beside) -> El {
    /// This many are simply built.
    const FEW: usize = 60;

    let p = u.p;
    let count = entries.len();
    let list_key = safe(&format!("{key} rows"));
    let mut tops = vec![0.0];
    if count > FEW {
        for entry in entries {
            let Some(height) = height(entry, p.hair) else { break };
            tops.push(tops[tops.len() - 1] + height + p.hair);
        }
    }
    let windowed = tops.len() == count + 1;
    let tops: Rc<[f32]> = tops.into();
    let [_, above, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, PAGE]);
    // The second is for a focus that is far from the window.
    let mut runs = [0..count, 0..0];
    if windowed {
        // Asked for here, it is right in the very frame that scrolls.
        let tops = tops.clone();
        let seen = u.cx.window_layout_with(&list_key, move |[_, y, _, _]| near(&tops, y - above, window));
        let (seen, held) = (seen.unwrap_or(0..FEW), held(u.s, key, entries));
        runs = if held.is_empty() {
            [seen, held]
        } else if held.end < seen.start {
            [held, seen]
        } else if seen.end < held.start {
            [seen, held]
        } else {
            [seen.start.min(held.start)..seen.end.max(held.end), 0..0]
        };
    }

    let mut list = col().key(list_key).w_full();
    let room = |key: &str, h: f32| el().key(key).w_full().h(h).a11y_hidden();
    let mut at = 0;
    for run in runs.into_iter().filter(|run| !run.is_empty()) {
        if run.start > at {
            let gap = tops[run.start] - p.hair - tops[at];
            list = match at {
                0 => list.child(room("above", gap)),
                _ => list.child(separator(p, "line between")).child(room("between", gap)),
            };
        }
        at = run.end;
        for i in run {
            for (j, row) in entry_rows(u, key, entries, i, beside).into_iter().enumerate() {
                if i + j > 0 {
                    list = list.child(separator(p, &safe(&format!("{} line {j}", entries[i].key))));
                }
                list = list.child(row);
            }
        }
    }
    if at < count {
        list = list.child(separator(p, "line")).child(room("below", tops[count] - p.hair - tops[at]));
    }
    if !windowed {
        return list;
    }
    let (key, zoom) = (key.to_string(), u.zoom);
    list.on_drawn_layout_tx(move |s: &mut AppState, [_, y, _, _], tx| {
        s.in_view.insert(key.clone(), near(&tops, y / zoom, window));
        // For when the focus moves. The view knows by itself.
        tx.live_only();
    })
}

/// What an entry is known by: the icon of an app, or a drawing of what kind of thing it is.
fn mark(u: &Ui, mark: &Mark) -> El {
    let p = u.p;
    let place = row().key("icon").size(ICON, ICON).center().a11y_hidden();
    let mut unlit = None;
    let glyph = match mark {
        Mark::Wifi(strength) => {
            unlit = Some(&icons::NETWORK);
            icons::wifi(*strength)
        }
        Mark::App(file) => {
            if let Some(place) = app_icon(u.s, file, place.clone()) {
                return place;
            }
            &icons::APPLICATIONS
        }
        Mark::Page(hub) => icons::hub(*hub),
        Mark::Reach { open: true } => &icons::GLOBE,
        Mark::Reach { open: false } => &icons::DISPLAYS,
        Mark::Device(kind) => icons::device(kind).unwrap_or(match u.s.active_hub {
            Hub::Bluetooth => &icons::BLUETOOTH,
            Hub::Disks => &icons::DISKS,
            _ => &icons::INPUT,
        }),
    };
    place
        .radius(p.corner(radius::CONTROL))
        .fill(p.t.control_track)
        // The waves that are missing, so that a weak network looks like one and not like a small icon.
        .children(unlit.map(|all| icon(all, 16.0).key("unlit").absolute(6.0, 6.0).color(p.t.text_secondary.alpha(0.3))))
        .child(icon(glyph, 16.0).key("glyph").color(p.t.text_secondary))
}

/// What gets the focus when something goes that has it, such as an entry that is removed: the next
/// entry `after` it that can take it, or the one `before`. Without any it is the page, or else Tab would
/// start over.
fn heir(s: &AppState, list: &str, before: &[&Entry], after: &[&Entry]) -> String {
    let next = after.iter().find(|entry| entry.pressable());
    match next.or_else(|| before.iter().rfind(|entry| entry.pressable())) {
        Some(entry) => safe(&format!("{list} {}", entry.key)),
        None => page_key(s.active_hub),
    }
}

/// The row of a slider that each entry of a list has, by the name and the icon of that.
fn slide_row(
    u: &Ui,
    key: &str,
    slide: &pages::Slide,
    (name, icon): (&str, Option<El>),
    about: &str,
    progress: &Progress,
) -> El {
    let (s, p, metric) = (u.s, u.p, slide.lever.metric);
    let Some(value) = slide.value else {
        let table = s.metrics.get(Metric::DisplaysLight);
        if table.state == State::Pending && !s.alone() {
            return skeleton_row(u, metric, slide.label, "");
        }
        return absent_row(u, key, slide.label, slide.none);
    };
    let (title, label) = match slide.label {
        "" => (name, slide.lever.called(name).1),
        own => (own, format!("{own}: {name}")),
    };
    let shown = s.moved(&slide.lever).unwrap_or(value);
    let held = s.drag.as_ref().is_some_and(|(of, _)| *of == slide.lever);
    let said = pages::write(metric, &Value::Number(shown));
    // As it was asked for, and not only once that is done.
    let mute = slide.mute.as_ref().map(|(on, flip)| match s.metrics.asked(flip).map(Call::turns_on) {
        Some(now) if now != *on => (now, flip.opposite()),
        _ => (*on, flip.clone()),
    });
    let muted = mute.as_ref().is_some_and(|(on, _)| *on);
    let control = slider(p, u.slider_width(), slide.lever.clone(), &label, shown, &said, (held, muted));
    let lever = slide.lever.clone();
    let about_it = label.clone();
    let value = typed_value(u, key, &said).pressed(move |s: &mut AppState| s.ask_value(&lever, &about_it));
    let value = value_box(value.a11y_hidden()).w(said_width(metric)).min_w(said_width(metric));
    let control = control.description(if muted { format!("Muted. {about}") } else { about.to_string() });
    let mute = mute.map(|(on, flip)| u.served(&format!("{key} mute"), mute_button(u, key, name, on, flip)));
    let control = row().key("control").gap(space::S3).center_y().children(mute).child(control).child(value);
    let control = u.needs_service(key, control);
    let row = match slide.label {
        // It isn't one of our names, and can be of any length.
        "" => item_row(u, key, icon, (title, "", "", ""), "", progress, (control, false)),
        _ => setting_row(p, key, title, "", progress, control),
    };
    level_row(u, key, &slide.lever, &label, shown, row)
}

/// The button that mutes what a slider in the row `key` is for.
fn mute_button(u: &Ui, key: &str, name: &str, on: bool, flip: Call) -> El {
    const MUTE: &str = "Mute";
    let own = format!("{key} mute");
    let glyph = if on { &icons::MUTED } else { &icons::SOUND };
    let (focus, of) = (own.clone(), name.to_string());
    let button = kit::icon_button(u.p, &own, glyph, &format!("{MUTE}: {name}"), CONTROL).role("switch").checked(on);
    let button = button.pressed(move |s: &mut AppState| {
        s.note_focus(Some(&focus));
        s.flip(&flip, MUTE, &of);
    });
    tipped(u, button, &own, if on { "Unmute" } else { MUTE }, (Side::Top, TIP_DELAY))
}

/// The button that leads to the page of what a row is about.
const SHOW: &str = "Show";

/// What that button does, `own` being its key: it goes there, and searches the list there for `sought`.
fn shows(own: String, home: pages::Found, sought: String) -> impl Fn(&mut AppState) {
    move |s| {
        s.lead(&home, &own);
        if let Some(list) = home.key.as_ref().filter(|_| !sought.is_empty()) {
            *s.field(list) = rune::TextEdit::new(&sought);
        }
    }
}

/// What the rows of a list keep room for, so that they line up, because others of it have it.
#[derive(Clone, Copy, Default)]
struct Beside<'a> {
    switches: bool,
    /// Whether some have buttons before their switch.
    both: bool,
    /// How wide the buttons are, if there are numbers, times or states before them to compare, with
    /// what keeps the first further from these than from the next button.
    buttons: f32,
    /// Whether any of them has an amount after its value.
    amounts: bool,
    /// Whether any of them has a button for its menu.
    more: bool,
    /// How far the last button of a row goes beyond the edge: see `Paint::quiet_reach`.
    reach: f32,
    /// What was typed into the search that looks through the list, whose words are marked in the rows.
    typed: &'a str,
    /// What stands over the values and the amounts, for whoever hears a row and not what is over it.
    names: [Option<&'static str>; 2],
}

impl Beside<'_> {
    fn of(p: Paint, all: &[Entry]) -> Self {
        let both = all.iter().any(|entry| entry.switch.is_some() && !entry.buttons.is_empty());
        let compared = both || all.iter().any(|entry| entry.amount.is_some() || !entry.exact.is_empty());
        let buttons = all.iter().filter(|_| compared).map(Beside::buttons_of).fold(0.0, f32::max);
        let buttons = if buttons > 0.0 { buttons + space::S2 } else { 0.0 };
        let switches = all.iter().any(|entry| entry.switch.is_some());
        let amounts = all.iter().any(|entry| entry.amount.is_some());
        let more = all.iter().any(Entry::has_more);
        Beside { switches, both, buttons, amounts, more, reach: p.quiet_reach(), typed: "", names: [None, None] }
    }

    /// How wide the buttons of a row are, with the gap before each.
    fn buttons_of(entry: &Entry) -> f32 {
        let wide = |label: &str| rune::text::advance(label, type_::LABEL).ceil() + 3.0 * space::S2;
        let leads = entry.leads.as_ref().map_or(0.0, |_| wide(SHOW));
        let more = if entry.has_more() { MORE_ROOM } else { 0.0 };
        entry.buttons.iter().map(|b| wide(&b.label)).sum::<f32>() + leads + more
    }

    /// What the bars of a list have after them.
    fn after(&self) -> f32 {
        if self.more { MORE_ROOM + MORE_EDGE } else { 0.0 }
    }

    /// How wide everything is that stands after the name of a row without a picker, bar or keys, with this much
    /// of its value.
    fn taken_by(&self, entry: &Entry, said: &str) -> f32 {
        let wide = |words: &str| kit::value_width(words, !entry.versioned);
        let value = match &entry.amount {
            // Its share changes all the time, and what is under its name isn't to change with that.
            Some(_) if said.ends_with('%') => wide(said).max(wide("100.0%")) + 2.0 * space::S2 + AMOUNT,
            Some(_) => wide(said) + 2.0 * space::S2 + AMOUNT,
            None if said.is_empty() => 0.0,
            None => wide(said).min(VALUE_ROOM) + space::S2,
        };
        let own = Beside::buttons_of(entry);
        // Only values and amounts line up before them.
        let compared = self.buttons > 0.0 && value > 0.0;
        let buttons = match own {
            _ if compared => self.buttons,
            0.0 => 0.0,
            // A value is further from them than they are from each other. Those without one for a menu may keep its room.
            _ => {
                own + if said.is_empty() { 0.0 } else { space::S2 }
                    + if self.more && !entry.has_more() { MORE_ROOM } else { 0.0 }
            }
        };
        let switch = self.both || entry.switch.is_some() || entry.locked.is_some();
        let copy = if entry.copies.is_empty() { 0.0 } else { MORE_ROOM };
        // The last of them goes beyond the edge, and what has a switch after it doesn't.
        let beyond = match () {
            _ if !entry.copies.is_empty() => -COPY_EDGE,
            _ if switch => 0.0,
            _ if own > 0.0 && self.more => -MORE_EDGE,
            _ if own > 0.0 || compared => self.reach,
            _ => 0.0,
        };
        // Each comes with the gap before it, and the first has none.
        (value + buttons + copy + if switch { SWITCH_ROOM } else { 0.0 } - space::S2 - beyond).max(0.0)
    }

    /// As much of the value of a row as there is room for beside its name and what stands after it: see
    /// [`path_within`]. What is typed into the search and is in there has to be seen.
    fn value_of<'e>(&self, u: &Ui, entry: &'e Entry) -> Cow<'e, str> {
        let value = entry.value.as_str();
        if entry.versioned || !entry.picks.is_empty() || !pages::marks(value, self.typed, 1).is_empty() {
            return value.into();
        }
        let wide = |words: &str, font| rune::text::advance(words, font).ceil() + 1.0;
        let under = if entry.copies == entry.detail { type_::CODE } else { type_::HINT };
        let name = wide(&entry.title, type_::STRONG).max(wide(&entry.detail, under)).min(NAME);
        let mark = entry.mark.as_ref().map_or(0.0, |_| ICON + ICON_GAP);
        let others = mark + self.taken_by(entry, value) - kit::value_width(value, true).min(VALUE_ROOM);
        path_within(value, (u.name_beside(others) - name).min(VALUE_ROOM), type_::CODE)
    }

    /// What a row with fewer buttons leaves free after its number, time or state.
    fn room_after(&self, entry: &Entry) -> f32 {
        let own = Beside::buttons_of(entry);
        // The room around the last word goes beyond the edge, but not into that of the switches.
        let last = if own > 0.0 || self.both { 0.0 } else { self.reach };
        (self.buttons - own - last).max(0.0)
    }
}

/// What the button for the menu of a row takes with the gap before it, and how far it goes beyond the edge for its
/// dots to end there.
const MORE_ROOM: f32 = CONTROL + space::S2;
const MORE_EDGE: f32 = -6.0;

/// The room to press around a switch.
const AROUND: f32 = 3.0;
/// What a switch takes with the gap before it.
const SWITCH_ROOM: f32 = space::S2 + AROUND + SWITCH.0;

/// What the value of a row may take at most.
const VALUE_ROOM: f32 = 260.0;

/// As wide as an amount gets: `999 MB`, `99.9 GB`.
const AMOUNT: f32 = 58.0;

/// The orders of a list, if it has any: those of which table, what they are called, and what is in it, such as `your services`.
type Orders = (Metric, &'static [&'static str], &'static str);

/// What stands over the rows of a list and the columns beside them, once it is known where these are.
/// A press on one that the list can be sorted by does so. It stays at the top of the page as long as any of
/// the rows are there: what a switch is for is only said here.
fn heads_row(u: &Ui, list: &str, heads: Heads, beside: Option<Beside>, orders: Option<Orders>) -> El {
    let p = u.p;
    let search = find_key(list);
    let stuck = orders.is_some() && place(u, &search) == Some(Ordering::Less);
    // Whoever hears a row is told by itself.
    let plain = |words: &str| text(words).key(words).font(type_::CAPTION).color(p.t.text_secondary).a11y_hidden();
    let head = |words: &'static str| {
        let place = orders.and_then(|(_, names, _)| names.iter().position(|name| *name == words));
        let Some(((table, _, rows), order)) = orders.zip(place) else { return plain(words) };
        let now = order == u.s.order_of(table);
        let does =
            if now { kit::capital(&format!("{rows} sorted by {words}")) } else { format!("Sort {rows} by {words}") };
        let key = safe(&format!("{list} order-{words}"));
        let search = search.clone();
        sorting(p, &key, words, now, words == heads.rows).label(does).pressed_tx(move |s, tx| {
            s.turn(table, order);
            // As when programs change places by themselves.
            tx.instant();
            if stuck {
                // The first rows of the new order are below it, and it stays under the pointer.
                tx.scroll_key_to(search.clone(), -(FIND + p.hair));
            }
        })
    };
    let columns = beside.map(|beside| {
        let columns = row().key("columns").gap(space::S2).center_y();
        match heads.beside {
            Columns::Switches(what) | Columns::Value(what) => columns.child(head(what)),
            Columns::Amounts([value, _]) if !beside.amounts => columns.child(head(value)),
            Columns::Amounts([value, amount]) => {
                let amount = row().key("amount-box").w(AMOUNT).justify_end().center_y().child(head(amount));
                columns.child(head(value)).child(amount.mr((beside.buttons - beside.reach).max(0.0)))
            }
            // Where the values are isn't known before the rows are there, with the buttons after them.
            Columns::Both(_, switches) if beside.names == [None, None] => columns.child(head(switches)),
            Columns::Both(value, switches) => {
                // From the end of the values to where the name of the switches begins, or what is before it.
                let sorts = orders.is_some_and(|(_, names, _)| names.contains(&switches));
                let arrow = if sorts { ARROW + ARROW_GAP + space::S1 } else { 0.0 };
                let name = rune::text::advance(switches, type_::CAPTION).ceil() + arrow;
                let between = beside.buttons + SWITCH_ROOM - name;
                let value = row().key("value-box").child(head(value)).mr((between - space::S2).max(0.0));
                columns.child(value).child(head(switches))
            }
        }
    });
    let line = row().key(safe(&format!("{list} heads"))).w_full().px(ROW_PAD).py(space::S2).justify_between();
    let edge = Shadow { y: p.hair, color: p.t.separator, ..Shadow::default() };
    // In the round corner of a card it must not lie over the edge.
    let line = line.fill(p.t.card).radius(p.corner(radius::CONTROL));
    line.sticky_top(0.0).stuck_shadow(edge).center_y().child(head(heads.rows)).children(columns)
}

/// What shows the order beside the name of a column, and the gap between them.
const ARROW: f32 = 12.0;
const ARROW_GAP: f32 = 2.0;

/// The name of a column that a list can be sorted by. The words stand where they would without a button
/// around them, and what shows the order is on their inner side.
fn sorting(p: Paint, key: &str, words: &'static str, now: bool, first: bool) -> El {
    const HIGH: f32 = 24.0;
    let color = if now { p.t.text } else { p.t.text_secondary };
    let words_shown = text(words).key(words).font(type_::CAPTION).color(color).a11y_hidden();
    let arrow = icon(&icons::CHEVRON_DOWN, ARROW).key("arrow").color(color).a11y_hidden();
    // Faint, it tells the columns that can be sorted by from the others.
    let arrow = if now { arrow } else { arrow.opacity(0.4) };
    let button =
        row().key(key).h(HIGH).my(-space::S1).px(space::S1).gap(ARROW_GAP).center().radius(p.corner(radius::CONTROL));
    let button = button.role("button");
    let button = button.focusable(true).ringed(p, key).hover(p.t.hover).press(p.t.press);
    match first {
        true => button.ml(-space::S1).children([words_shown, arrow]),
        false => button.mr(-space::S1).children([arrow, words_shown]),
    }
}

/// The rows of one of these entries.
fn entry_rows(u: &Ui, list: &str, entries: &[&Entry], i: usize, beside: Beside) -> Vec<El> {
    let (s, p, entry) = (u.s, u.p, entries[i]);
    let typed = beside.typed;
    if entry.heads {
        let words = text(&entry.title).key("heading").role("heading").level(3).font(type_::SECTION);
        let line = row().key(safe(&format!("{list} {}", entry.key))).w_full().h(HEADING).px(ROW_PAD).pb(space::S2);
        return vec![line.items_end().child(words.color(p.t.text_secondary))];
    }
    // Devices and programs may tell no name. The buttons must still say what they are for.
    let title = if entry.title.trim().is_empty() { "No name" } else { entry.title.as_str() };
    let key = format!("{list} {}", entry.key);
    let (name, progress) = (entry.name(), Progress::of(u, entry.work_keys()));
    let about = progress.about(&entry.detail);
    if let Some(slide) = entry.slide.as_ref().filter(|slide| slide.label.is_empty()) {
        let row =
            slide_row(u, &safe(&key), slide, (title, entry.mark.as_ref().map(|of| mark(u, of))), &about, &progress);
        return vec![row.focus_return(heir(s, list, &entries[..i], &entries[i + 1..]).as_str())];
    }

    let mut control = row().key("control").gap(space::S2).center_y().shrink().min_w(0.0);
    // "1 crash" and "2 crashes" say what they are, below "Crashes".
    let counts = |column: &str, value: &str| {
        let last = value.rsplit(' ').next().unwrap_or_default();
        !last.is_empty() && column.to_lowercase().starts_with(last)
    };
    let told = |words: El, column: Option<&str>, value: &str| match column.filter(|column| !counts(column, value)) {
        Some(column) => words.label(format!("{column}: {value}")),
        None => words,
    };
    if entry.switch.is_none() {
        // As its value does. A switch slides, though, and what is beside one hardly ever changes.
        control = control.instant_changes();
    }
    let value_shown = beside.value_of(u, entry);
    if !entry.value.is_empty() {
        let color = if entry.alert { p.danger } else { p.t.text_secondary };
        let words = (&*entry.value, &*value_shown, &*entry.exact);
        let value = value_within(u, &safe(&key), words, !entry.versioned, typed).color(color);
        let value = told(value, beside.names[0], &entry.value);
        let room = VALUE_ROOM - if entry.amount.is_some() { AMOUNT + space::S2 } else { 0.0 };
        let after = match entry.exact.is_empty() && !beside.both {
            false => beside.room_after(entry),
            // Further from a button than buttons are from each other, as in lists that are compared.
            true if entry.amount.is_none() && entry.level.is_none() && Beside::buttons_of(entry) > 0.0 => space::S2,
            true => 0.0,
        };
        control = control.child(value_box(value).max_w(room).mr(after));
    }
    if let Some(amount) = &entry.amount {
        let words = marked(p, amount, typed, 1).key("words").font(type_::VALUE).color(p.t.text_secondary);
        let words = told(words, beside.names[1], amount);
        let amount = row().key("amount-box").w(AMOUNT).justify_end().children((!amount.is_empty()).then_some(words));
        control = control.child(amount.mr(beside.room_after(entry)));
    }
    // After the value, whose length differs, so that the bars of a list line up.
    if let Some((level, width)) = entry.level.zip(u.level_width(beside.after())) {
        control = control.child(row().key("level-box").w(width).child(meter(p, &name, level)));
    }
    if !entry.keys.is_empty() {
        control = control.child(shortcuts(p, &entry.keys, typed));
    }
    for (i, b) in entry.buttons.iter().enumerate() {
        let button = press(u, &format!("{key} button {i}"), &name, b, Weight::Quiet);
        control = control.child(button.description(about.clone()));
    }
    if let Some((home, sought)) = entry.leads.clone() {
        let own = safe(&format!("{key} show"));
        let show = button(p, &own, SHOW, Weight::Quiet, true).label(format!("Show: {name}"));
        control = control.child(show.description(about.clone()).pressed(shows(own, home, sought)));
    }
    let pressed = !entry.buttons.is_empty() || entry.leads.is_some();
    let (does, other) = entry.copied();
    // A value is copied as it is.
    let other = if entry.copies.is_empty() { kit::bare(other) } else { other.into() };
    let copied = (entry.title.as_str(), (does, &*other));
    // Only those of the dock can be moved. This is where it is among them.
    let ids: Vec<&String> = entries.iter().filter(|of| entry.moves && of.moves).map(|of| &of.key).collect();
    let at = ids.iter().position(|id| **id == entry.key).unwrap_or(0);
    let does = acts(u, &key, entry);
    let offers = match entry.docks {
        _ if entry.moves => kit::dock_offers(u, (&entry.key, at, ids.len()), copied, does),
        true => kit::app_offers(u, &entry.key, copied, does),
        false => kit::entry_offers(copied, does),
    };
    let offers = if entry.hides() { kit::hiding(offers, &entry.copies) } else { offers };
    // Bars and buttons line up with those that have one after them.
    let keeps_room = beside.more && (entry.level.is_some() || pressed && !beside.both);
    if entry.has_more() {
        control = control.child(kit::more_button(u, &safe(&key), &more_key(&key), &name, offers.clone()));
    } else if keeps_room {
        control = control.child(el().key("no-more").w(CONTROL).a11y_hidden());
    }
    let last = if entry.has_more() || keeps_room { Some(MORE_EDGE) } else { pressed.then(|| -p.quiet_reach()) };
    if let Some(edge) = last.filter(|_| entry.picks.is_empty() && entry.switch.is_none()) {
        // The word or the dots end where the values and buttons of other rows do, not the room around them.
        control = control.mr(if beside.both { SWITCH_ROOM } else { edge });
    }
    if beside.both && entry.buttons.is_empty() && entry.switch.is_none() {
        // Below what stands over the switches it would seem to be about that.
        control = control.mr(SWITCH_ROOM);
    }
    if !entry.copies.is_empty() {
        let hides = entry.hides();
        let after = if hides { format!("{name} copied for 1 minute") } else { format!("{name} copied") };
        let named = [&*format!("Copy: {name}"), &*after];
        // Not told its value, which may be thousands of letters.
        control = control.child(copy_button(u, &safe(&key), named, "", (&entry.copies, hides))).mr(COPY_EDGE);
    }
    let pick = |pick: &pages::Pick| {
        // As it was chosen, and not only once that is done.
        let mut chosen = pick.clone();
        let choice = |option: &Offered| (pick.choose)(&option.value);
        if let Some(asked) = pick.options.first().and_then(|any| s.metrics.asked(&choice(any)))
            && let Some(option) = pick.options.iter().find(|option| choice(option) == *asked)
        {
            chosen.now = option.value.clone();
        }
        let (now, of) = (chosen.now.clone(), name.to_string());
        let run = move |s: &mut AppState, value: &str| s.choose(&chosen, value, &of);
        // Every row of the list has one of this name.
        let label = format!("{}: {name}", pick.label);
        let own = format!("{key} {}", pick.label);
        let picker = picker(u, &own, &label, &pick.options, &now, run);
        u.needs_service(&safe(&format!("{own}-trigger")), picker.description(about.clone()))
    };
    // One picker fits beside the name. More get a line each.
    let several = entry.picks.len() > 1;
    if let [only] = &entry.picks[..] {
        // In a very narrow row it gives way before the switch after it leaves the card, by as much as the others.
        let room = u.left_beside(if beside.switches { SWITCH_ROOM } else { 0.0 });
        control = control.child(pick(only).w(u.control_width().min(room)).shrink().min_w(0.0));
        if beside.switches && entry.switch.is_none() && entry.locked.is_none() {
            // Where others have their switch, so that the pickers of the list line up.
            control = control.mr(SWITCH_ROOM);
        }
    }
    // With nothing else to press, the row is the switch, as that of a setting is. Beside a button, a
    // miss would switch something.
    let troubled = entry.alert && entry.value.is_empty();
    let whole =
        entry.switch.is_some() && entry.buttons.is_empty() && entry.picks.is_empty() && !entry.has_more() && !troubled;
    let flips = |e: El, key: &str, what: &'static str, on: bool, flip: &Call| {
        let (own, flip, of) = (key.to_string(), flip.clone(), name.to_string());
        // Only on the way that it asks about.
        let asks = entry.asks.clone().filter(|b| matches!(&b.does, Does::Run(call) if *call == flip));
        let flip = move |s: &mut AppState| {
            s.note_focus(Some(&own));
            match &asks {
                Some(asks) => ask_first(s, &of, asks),
                None => s.flip(&flip, what, &of),
            }
        };
        switchable(e, p, &format!("{what}: {name}"), on, flip).description(about.clone())
    };
    let holder = |key: &str, on: bool| {
        let holder = row().key(key.to_string()).padding(AROUND).radius(14.0);
        // The switch lines up with those of other rows, not the room to press around it.
        u.fades(holder.mr(-AROUND).child(toggle_switch(p, key, on)))
    };
    if let Some((what, first)) = entry.locked {
        let key = safe(&format!("{key} switch"));
        let switch = holder(&key, false);
        let switch = if s.alone() { switch } else { faint(switch) };
        let switch = switch.role("switch").checked(false).disabled(true);
        let switch = switch.label(format!("{what}: {name}")).description(first);
        // What is disabled doesn't hear the pointer.
        let around = safe(&format!("{key} locked"));
        control =
            control.child(tipped(u, row().key(around.clone()).child(switch), &around, first, (Side::Top, TIP_DELAY)));
    }
    // As it was flipped, and not only once that is done.
    let switch = entry.switch.as_ref().map(|(what, on, flip)| match s.metrics.asked(flip).map(Call::turns_on) {
        Some(now) if now != *on => (*what, now, flip.opposite()),
        _ => (*what, *on, flip.clone()),
    });
    if let Some((what, on, flip)) = &switch {
        let on = *on;
        let key = safe(&format!("{key} switch"));
        let holder = holder(&key, on);
        let switch = if whole { holder } else { u.served(&key, flips(holder, &key, what, on, flip)) };
        control = control.child(tipped(u, switch, &key, what, (Side::Top, TIP_DELAY)));
    }

    let moving = entry.moves.then(|| {
        let keys = ids.iter().map(|id| safe(&format!("{list} {id}"))).collect();
        let all: Vec<String> = ids.into_iter().cloned().collect();
        Moving::of(u, keys, move |s: &mut AppState, at, to| s.move_app(&all[at], to))
    });
    let icon = entry.mark.as_ref().map(|of| mark(u, of));
    let icon = match &moving {
        Some(moving) => icon.map(|icon| moving.handle(u, at, icon)),
        None => icon,
    };
    let row = if troubled {
        problem_row(p, &safe(&key), icon, (title, &entry.detail), typed, &progress, control)
    } else {
        let detail = entry.detail.as_str();
        // What is beside it is as wide as it says.
        let bar = entry.level.zip(u.level_width(beside.after())).filter(|_| entry.buttons.is_empty());
        let value = rune::text::advance(&entry.value, type_::VALUE).ceil();
        let code = if !detail.is_empty() && entry.copies == entry.detail { detail } else { &entry.code };
        let marked = icon.as_ref().map_or(0.0, |_| ICON + ICON_GAP);
        let (shown, room) = match bar {
            Some((_, width)) => {
                let room = u.name_beside(value + space::S2 + width + beside.after());
                (parts_within(detail, room), Some(room))
            }
            None if !entry.exact.is_empty() => {
                let room = u.name_beside(marked + value + (beside.buttons - space::S2).max(0.0));
                (change_within(detail, room), Some(room))
            }
            None if entry.placed => {
                // Its share changes all the time, and the folder isn't to change with that.
                let share = rune::text::advance("100.0%", type_::VALUE).max(value);
                let room = u.name_beside(ICON + ICON_GAP + share + 2.0 * space::S2 + AMOUNT + beside.buttons);
                (folder_within(detail, room), Some(room))
            }
            None if entry.keys.is_empty() && entry.picks.is_empty() => {
                let room = u.name_beside(marked + beside.taken_by(entry, &value_shown));
                (code_within(detail, code, room), Some(room))
            }
            None => (Cow::Borrowed(detail), None),
        };
        // What is searched for has to be seen.
        let shown = match room.filter(|_| !typed.trim().is_empty()) {
            Some(room) => {
                let font = if code == detail { type_::CODE } else { type_::HINT };
                // What is still too long is cut off somewhere.
                let whole = |words, font| if rune::text::advance(words, font) <= room { words } else { "" };
                let seen = [whole(title, type_::STRONG), &entry.value, whole(&shown, font)];
                let found = passage(detail, &seen, typed, room, font);
                found.map_or(shown, Cow::Owned)
            }
            None => shown,
        };
        let words = (title, detail, &*shown, code);
        // The keys of a shortcut have a letter, and not its name.
        let typed = if !entry.keys.is_empty() && pages::only_keys(typed).is_some() { "" } else { typed };
        item_row(u, &safe(&key), icon, words, typed, &progress, (control, whole))
    };
    let row = if s.sought.as_ref() == Some(&key) { row.fill(p.selected) } else { row };
    let row = match &switch {
        Some((what, on, flip)) if whole => {
            let row = flips(row, &safe(&key), what, *on, flip);
            u.served(&safe(&key), row)
        }
        _ => row,
    };
    // Whoever looks one up or types it into a terminal needs its name as it is.
    let own = safe(&key);
    let row = kit::about(u, &own, offers, row);
    let mut out = match moving {
        Some(moving) => {
            u.lines.replace(moving.lines.clone());
            let (id, of) = (entry.key.clone(), own.clone());
            let row = row.on_key(by_keys(move |s, by, tx| {
                if let Some(to) = at.checked_add_signed(by) {
                    s.move_app(&id, to);
                    tx.scroll_into_view(of.clone());
                }
            }));
            let said = s.moved_app.as_ref().filter(|(id, _)| *id == entry.key).map(|(_, said)| said.clone());
            vec![moving.place(p, at, row.child(heard(said.unwrap_or_default())))]
        }
        None => vec![row],
    };
    if several {
        for one in &entry.picks {
            // Who searched for it is led to the first.
            let key = if i == 0 { format!("{list} {}", one.label) } else { format!("{key} {} row", one.label) };
            let row = setting_row(p, &safe(&key), one.label, "", &Progress::default(), pick(one));
            out.push(if s.sought.as_ref() == Some(&key) { row.fill(p.selected) } else { row });
        }
    }
    if let Some(slide) = &entry.slide {
        // Who searched for it is led to the first.
        let metric = slide.lever.metric.name();
        let key = if i == 0 { metric.to_string() } else { format!("{metric} {}", slide.lever.item) };
        let row = slide_row(u, &safe(&key), slide, (&name, None), &about, &Progress::default());
        out.push(if i == 0 && s.sought.as_deref() == Some(metric) { row.fill(p.selected) } else { row });
    }
    if entry.pressable() {
        let heir = heir(s, list, &entries[..i], &entries[i + 1..]);
        out = out.into_iter().map(|row| row.focus_return(heir.as_str())).collect();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_has_room_for_all_it_says() {
        /// How wide a character of a value is.
        const LETTER: f32 = 7.3;
        let sliders = Metric::ALL.iter().copied().filter(|m| m.writable() && m.kind() == Kind::Level);
        for metric in sliders {
            let Some((min, max, step)) = metric.range() else { continue };
            let steps = ((max - min) / step).round() as usize;
            for i in 0..=steps {
                let said = pages::write(metric, &Value::Number(min + i as f64 * step));
                let width = said.chars().count() as f32 * LETTER;
                assert!(width <= said_width(metric), "{}: {said}", metric.name());
            }
        }
    }
}

//! The sections of a page, and what stands in them.

use rune::tok::space;
use rune::{El, col, icon, row};

use super::buttons::press;
use super::links::{link_row, wellness_row};
use super::lists::entries;
use super::rooms::room_key;
use super::settings::{chosen_first, counted, reading, remark, setting, stopped_row};
use crate::metrics::{Metric, Picture, State};
use crate::pages::{self, Item, List, Section};
use crate::state::AppState;
use crate::ui::kit::{
    self, Progress, Ui, Weight, block, makes_way, maybe_nothing, note_row, nothing, rows, rows_between, safe, sentence,
    setting_row, skeleton_cards,
};
use crate::ui::{charts, drawings, icons};

/// Nothing where its lists have nothing to show.
pub(super) fn section(u: &Ui, i: usize, section: &'static Section) -> Option<El> {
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
                let sought = metrics.iter().map(|m| m.name()).find(|name| u.s.arrival.sought.as_deref() == Some(name));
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
                let sought = u.s.arrival.sought.as_deref() == Some(Metric::AppearanceAccent.name());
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
                            s.still.over_row = inside.then_some(item);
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
        s.still.over = inside.then_some(section);
        s.hold_rows();
    });
    let sought =
        |item: &Item| matches!(item, Item::List(_)) && u.s.arrival.sought.as_deref() == Some(item.key().as_str());
    let title = (section.title, section.items.iter().any(sought));
    Some(makes_way(block(u.p, &format!("section-{i}"), title, aside, body)))
}

/// What a list that its page is there for shows without rows, or None if it has some.
fn unfilled(u: &Ui, item: &Item, list: &List) -> Option<El> {
    let (s, hub, how) = (u.s, u.s.active_hub, list.filled?);
    let key = safe(&format!("{} nothing", item.key()));
    if list.metrics.iter().any(|metric| u.reading(*metric)) {
        let had = s.memory.lists.get(&room_key(hub, &item.key()))?;
        // Where it couldn't be read, a line says why.
        let missing = list.table().is_some_and(|table| s.memory.missing.contains_key(table.name()));
        return (had.rows == 0 && !missing).then(|| maybe_nothing(u.p, &key));
    }
    let known = list.table().and_then(|table| remark(s.metrics.get(table))).is_none();
    (known && list.entries(s).is_empty()).then(|| nothing(u.p, &key, icons::hub(hub), list.none, how))
}

/// A list with a card for each entry, as each has the same settings as the others.
fn cards(u: &Ui, item: &Item, list: &List) -> Vec<El> {
    let had = u.s.memory.lists.get(&room_key(u.s.active_hub, &item.key())).copied();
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
    let marked = !matches!(item, Item::List(_)) && u.s.arrival.sought.as_deref() == Some(item.key().as_str());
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

/// The picture of the account, with somebody in its place while there is none that can be drawn. And whether there
/// is one that can't.
pub(super) fn avatar(u: &Ui) -> (El, bool) {
    const SIZE: f32 = 36.0;
    let picture = u.s.metrics.text(Metric::AccountsPicture).map(|file| u.s.metrics.picture(file));
    let circle = row().key("picture").size(SIZE, SIZE).center().radius(SIZE / 2.0);
    let drawn = match &picture {
        // Without a line around it, one with a pale edge would run into the card.
        Some(Picture::There(image)) => circle
            .role("image")
            .label("Your picture")
            .pixels_fit(image.pixels(), rune::SurfaceFit::Fill)
            .border(u.p.hair, u.p.t.card_border),
        _ => circle
            .fill(u.p.t.control_track)
            .child(icon(&icons::ACCOUNTS, 18.0).key("nobody").color(u.p.t.text_secondary))
            .a11y_hidden(),
    };
    (drawn, matches!(picture, Some(Picture::Missing)))
}

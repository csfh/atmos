//! The sections of a page, and what stands in them.

use rune::tok::space;
use rune::{El, col, icon, row};

use super::buttons::press;
use super::links::{link_row, wellness_row};
use super::lists::entries;
use super::settings::{chosen_first, counted, reading, remark, setting, stopped_row};
use crate::metrics::{Metric, Picture, State};
use crate::pages::{self, Drawing, Item, List, Section};
use crate::phrases::{mid_sentence, sentence};
use crate::state::{AppState, safe};
use crate::ui::kit::{
    Progress, Ui, Weight, block, makes_way, maybe_nothing, note_row, nothing, rows, rows_between, setting_row,
    skeleton_cards,
};
use crate::ui::{charts, drawings, icons};

/// Nothing where its lists have nothing to show.
pub(super) fn section(u: &Ui, i: usize, section: &'static Section) -> Option<El> {
    let mut body = Body {
        u,
        section,
        missing: missing(u, section),
        shown: Vec::new(),
        gathered: Vec::new(),
        charted: Vec::new(),
        aside: None,
        listed: false,
        carded: false,
    };
    for item in section.items {
        body.add(item);
    }
    body.close();
    body.close_charts();
    if body.shown.is_empty() {
        return None;
    }
    let shown = col().key("body").w_full().gap(space::S3).children(body.shown.into_iter().map(makes_way));
    let shown = shown.on_hover_change(|s: &mut AppState, inside, _| {
        s.still.over = inside.then_some(section);
        s.hold_rows();
    });
    let sought =
        |item: &Item| matches!(item, Item::List(_)) && u.s.arrival.sought.as_deref() == Some(item.key().as_str());
    let title = (section.title, section.items.iter().any(sought));
    Some(makes_way(block(u.p, &format!("section-{i}"), title, body.aside, shown)))
}

/// Settings that this machine doesn't have: their names, which they are, and why.
type Missing = (String, Vec<Metric>, String);

/// What a section shows, as far as it is built.
struct Body<'a> {
    u: &'a Ui<'a>,
    section: &'static Section,
    missing: Vec<Missing>,
    shown: Vec<El>,
    /// Rows gather in a card until something is drawn on the page itself.
    gathered: Vec<El>,
    /// Charts, until something else follows.
    charted: Vec<El>,
    /// What stands beside the title.
    aside: Option<El>,
    /// There was a list, or one with a card for each of its rows.
    listed: bool,
    carded: bool,
}

impl Body<'_> {
    /// Ends the card that rows have gathered in.
    fn close(&mut self) {
        if !self.gathered.is_empty() {
            let lines = self.u.lines.take();
            let card = rows_between(self.u.p, std::mem::take(&mut self.gathered), &lines);
            self.shown.push(card.key(format!("card-{}", self.shown.len())));
        }
    }

    fn close_charts(&mut self) {
        if !self.charted.is_empty() {
            self.shown.push(charts::together(self.u, std::mem::take(&mut self.charted)));
        }
    }

    /// Shows something on the page itself.
    fn alone(&mut self, e: impl IntoIterator<Item = El>) {
        self.close();
        self.shown.extend(e);
    }

    fn add(&mut self, item: &'static Item) {
        let u = self.u;
        let below = self.listed;
        self.listed |= matches!(item, Item::List(_));
        if let Item::Draw(drawing, _) = item
            && self.draw_beside(*drawing)
        {
            return;
        }
        if let Some(missing) = self.missing_with(item) {
            // One line says so for all of them, where the first would be.
            if item.sets() == Some(missing.1[0]) {
                let line = missing_row(u, self.section, missing);
                self.gathered.push(line);
            }
            return;
        }
        if is_left_out(u, item) {
            return;
        }
        match item {
            // Charts and displays have a card each, so what is said of all of them stands on the page itself.
            Item::Note(note) if self.aside.is_some() || self.carded => {
                self.alone([note_row(u.p, &item.key(), note).px(space::S1).py(0.0)]);
                return;
            }
            Item::Chart(metric, label) => {
                self.close();
                self.charted.extend(charts::chart(u, *metric, label));
                return;
            }
            _ => self.close_charts(),
        }
        match item {
            Item::List(list) if list.table() == Some(Metric::DisplaysConnected) => {
                self.alone(cards(u, item, list));
                self.carded = true;
            }
            Item::List(list) if let Some(nothing) = unfilled(u, item, list) => self.alone([nothing]),
            // Its rows are in the cards of the list then.
            Item::Set(metric, ..) if pages::is_apart(u.s, *metric) => {}
            // The accents are a drawing that sits in a row.
            Item::Draw(Drawing::Accents, _) => {
                let sought = u.s.arrival.sought.as_deref() == Some(Metric::AppearanceAccent.name());
                let row = drawings::accents(u);
                self.gathered.push(if sought { row.fill(u.p.selected) } else { row });
            }
            Item::Draw(drawing, _) => {
                if *drawing == Drawing::Themes {
                    self.aside = drawings::shades(u);
                }
                self.alone([drawings::draw(u, *drawing)]);
            }
            _ => self.gather(item, below),
        }
    }

    /// Draws what has a place of its own, or may have nothing to show. False if it is drawn like all others.
    fn draw_beside(&mut self, drawing: Drawing) -> bool {
        match drawing {
            Drawing::Span => self.aside = Some(drawings::span(self.u)),
            Drawing::Wellness => self.gathered.push(wellness_row(self.u)),
            Drawing::Arrangement => {
                if let Some(arrangement) = drawings::arrangement(self.u) {
                    self.alone([arrangement]);
                }
            }
            _ => return false,
        }
        true
    }

    /// The settings that this machine doesn't have for the same reason as this one, if it lacks it.
    fn missing_with(&self, item: &Item) -> Option<&Missing> {
        let of = item.sets()?;
        self.missing.iter().find(|(_, metrics, _)| metrics.contains(&of))
    }

    /// Adds the rows of an item to the card. What is `below` a list notes that the pointer is on it: the list above
    /// it may grow at any time, and has buttons of its own.
    fn gather(&mut self, item: &'static Item, below: bool) {
        let mut rows = row_of(self.u, item);
        if below && rows.len() == 1 {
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
        self.gathered.extend(rows);
    }
}

/// Whether there is nothing to do or to say for now.
fn is_left_out(u: &Ui, item: &Item) -> bool {
    match item {
        Item::Run(run) => pages::is_needless(u.s, run.action),
        Item::Note(note) => pages::is_idle(u.s, note),
        _ => false,
    }
}

/// The line that says what of a section this machine doesn't have.
fn missing_row(u: &Ui, section: &Section, (labels, metrics, reason): &Missing) -> El {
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
    let all = metrics.len() == section.items.iter().filter(other).count();
    let line = stopped_row(u, &key, labels, reason).unwrap_or_else(|| {
        let told = match pages::absent(reason) {
            _ if !all => format!("{labels}: {reason}."),
            failed if failed.contains(": ") => sentence(&failed),
            // As lists say that they are empty.
            none => none,
        };
        note_row(u.p, &key, &told)
    });
    if sought.is_some() { line.fill(u.p.selected) } else { line }
}

/// What a list that its page is there for shows without rows, or None if it has some.
fn unfilled(u: &Ui, item: &Item, list: &List) -> Option<El> {
    let (s, hub, how) = (u.s, u.s.active_hub, list.filled?);
    let key = safe(&format!("{} nothing", item.key()));
    if list.metrics.iter().any(|metric| u.reading(*metric)) {
        let had = s.memory.room(hub, &item.key())?;
        // Where it couldn't be read, a line says why.
        let missing = list.table().is_some_and(|table| s.memory.missing.contains_key(table.name()));
        return (had.rows == 0 && !missing).then(|| maybe_nothing(u.p, &key));
    }
    let known = list.table().and_then(|table| remark(s.metrics.get(table))).is_none();
    (known && list.entries(s).is_empty()).then(|| nothing(u.p, &key, icons::hub(hub), list.none, how))
}

/// A list with a card for each entry, as each has the same settings as the others.
fn cards(u: &Ui, item: &Item, list: &List) -> Vec<El> {
    let had = u.s.memory.room(u.s.active_hub, &item.key());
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
fn missing(u: &Ui, section: &Section) -> Vec<Missing> {
    let mut all: Vec<Missing> = Vec::new();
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
                *labels += &format!(", {}", mid_sentence(label));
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

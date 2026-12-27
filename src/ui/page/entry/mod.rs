//! The rows of one entry of a list.

mod beside;
mod control;
mod mark;
mod moving;
mod offers;
mod picks;
mod slide;
mod switches;
mod under;
mod values;
mod words;

use atmos_protocol::view::Entry;
use rune::tok::space;
use rune::{El, row, text};

pub(super) use beside::{AMOUNT, Beside, SWITCH_ROOM};

use super::lists::{HEADING, Shown, heir};
use crate::state::{Offering, row_key, safe};
use crate::theme::type_;
use crate::ui::kit::{Progress, ROW_PAD, Ui, about, item_row, joined, problem_row, setting_row};
use mark::mark;
use moving::Movable;
use slide::slide_row;

/// An entry that is drawn, with what several of its parts need.
struct Line<'a> {
    u: &'a Ui<'a>,
    list: &'a str,
    entry: &'a Entry,
    beside: &'a Beside<'a>,
    /// Of the list and of the entry in it.
    key: String,
    title: &'a str,
    detail: String,
    /// What it is called where its row isn't seen, and what is said of it there.
    name: String,
    about: String,
    progress: Progress<'a>,
    movable: Option<Movable<'a>>,
}

/// The rows of the `i`th of these entries.
pub(super) fn entry_rows(u: &Ui, list: &str, all: &[Shown], i: usize, beside: &Beside) -> Vec<El> {
    let entry = all[i].entry;
    if all[i].heads {
        return vec![heading(u, list, entry)];
    }
    let (progress, detail) = (Progress::of(u, entry.keys()), joined(&entry.detail));
    let line = Line {
        u,
        list,
        entry,
        beside,
        key: row_key(list, entry),
        // Devices and programs may tell no name. The buttons must still say what they are for.
        title: if entry.title.trim().is_empty() { "No name" } else { &entry.title },
        name: entry.name(),
        about: progress.about(&detail),
        detail,
        progress,
        movable: Movable::of(all, entry),
    };
    let rows = match line.only_slider() {
        Some(row) => vec![row],
        None => std::iter::once(line.row()).chain(line.rows_under()).collect(),
    };
    if !entry.is_pressable() {
        return rows;
    }
    let next = heir(u.s, list, &all[..i], &all[i + 1..]);
    rows.into_iter().map(|row| row.focus_return(next.as_str())).collect()
}

/// What stands over the entries that follow it.
fn heading(u: &Ui, list: &str, entry: &Entry) -> El {
    let words = text(&entry.title).key("heading").role("heading").level(3).font(type_::SECTION);
    let line = row().key(safe(&row_key(list, entry))).w_full().h(HEADING).px(ROW_PAD).pb(space::S2);
    line.items_end().child(words.color(u.p.t.text_secondary))
}

impl Line<'_> {
    /// Marks a row that a search has led to.
    fn sought(&self, key: &str, row: El) -> El {
        if self.u.s.arrival.seeks(key) { row.fill(self.u.p.selected) } else { row }
    }

    /// The only row of an entry that is a slider by itself.
    fn only_slider(&self) -> Option<El> {
        let slide = self.entry.slide.as_ref().filter(|slide| slide.label.is_empty())?;
        let icon = self.entry.mark.as_ref().map(|of| mark(self.u, of));
        let explained = self.entry.explains.then_some(&*self.detail);
        let row =
            slide_row(self.u, &safe(&self.key), slide, (self.title, icon), (&self.about, explained), &self.progress);
        Some(self.sought(&self.key, row))
    }

    /// The row with its name.
    fn row(&self) -> El {
        let (u, entry, own) = (self.u, self.entry, safe(&self.key));
        let offers = self.offers();
        let moving = self.movable.as_ref().map(|movable| movable.rows(u, self.list));
        let icon = entry.mark.as_ref().map(|of| mark(u, of));
        let icon = match (&moving, &self.movable) {
            (Some(moving), Some(movable)) => icon.map(|icon| moving.handle(u, movable.at, icon)),
            _ => icon,
        };
        let row = self.sought(&self.key, self.named(&own, icon, &offers));
        let row = if self.is_switch() { u.served(&own, self.flips(row, &own)) } else { row };
        let row = about(u, &own, offers, row);
        match (moving, &self.movable) {
            (Some(moving), Some(movable)) => movable.moved(u, &moving, self.list, entry, row),
            _ => row,
        }
    }

    /// Its name, what there is to say of it, and all that stands beside these.
    fn named(&self, own: &str, icon: Option<El>, offers: &[Offering]) -> El {
        let (u, entry, detail) = (self.u, self.entry, &*self.detail);
        let control = self.control(offers);
        if entry.is_troubled() {
            return problem_row(u.p, own, icon, (self.title, detail), self.beside.typed, &self.progress, control);
        }
        if entry.explains {
            return setting_row(u.p, own, self.title, detail, &self.progress, control);
        }
        let (shown, code) = self.words(icon.is_some());
        // The keys of a shortcut have a letter, and not its name.
        let typed = if self.beside.only_keys { "" } else { self.beside.typed };
        item_row(u, own, icon, (self.title, detail, &shown, code), typed, &self.progress, (control, self.is_switch()))
    }
}

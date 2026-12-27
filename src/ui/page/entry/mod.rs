//! The rows of one entry of a list.

mod controls;
mod slide;
mod words;

use rune::tok::space;
use rune::{El, icon, row, text};

use super::beside::Beside;
use super::buttons::{acts, ask_first};
use super::lists::HEADING;
use super::long_list::heir;
use crate::hub::Hub;
use crate::metrics::Call;
use crate::pages::{self, Does, Entry, Mark};
use crate::phrases::bare;
use crate::state::{AppState, Offering, safe};
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{
    self, ICON, Moving, Progress, ROW_PAD, Ui, app_icon, by_keys, heard, item_row, problem_row, setting_row, switchable,
};
use slide::slide_row;

/// What a switch or a picker is called where its row isn't seen.
fn called(what: &str, name: &str) -> String {
    if what.is_empty() { name.into() } else { format!("{what}: {name}") }
}

/// What an entry is known by: the icon of an app, or a drawing of what kind of thing it is.
pub(super) fn mark(u: &Ui, mark: &Mark) -> El {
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

/// An entry that is drawn, with what several of its parts need.
struct Line<'a> {
    u: &'a Ui<'a>,
    entry: &'a Entry,
    beside: Beside<'a>,
    /// Of the list and of the entry in it.
    key: String,
    title: &'a str,
    /// What it is called where its row isn't seen, and what is said of it there.
    name: String,
    about: String,
    progress: Progress<'a>,
    /// Those of the dock, which can be moved, and where this is among them.
    movable: Vec<&'a String>,
    at: usize,
}

/// The rows of one of these entries.
pub(super) fn entry_rows(u: &Ui, list: &str, entries: &[&Entry], i: usize, beside: Beside) -> Vec<El> {
    let entry = entries[i];
    if entry.heads {
        return vec![heading(u, list, entry)];
    }
    let progress = Progress::of(u, entry.work_keys());
    let movable: Vec<&String> = entries.iter().filter(|of| entry.moves && of.moves).map(|of| &of.key).collect();
    let line = Line {
        u,
        entry,
        beside,
        key: format!("{list} {}", entry.key),
        // Devices and programs may tell no name. The buttons must still say what they are for.
        title: if entry.title.trim().is_empty() { "No name" } else { &entry.title },
        name: entry.name(),
        about: progress.about(&entry.detail),
        progress,
        at: movable.iter().position(|id| **id == entry.key).unwrap_or(0),
        movable,
    };
    let heir = || heir(u.s, list, &entries[..i], &entries[i + 1..]);
    if let Some(row) = line.only_slider() {
        return vec![row.focus_return(heir().as_str())];
    }
    let mut rows = vec![line.row(list)];
    rows.extend(line.more_rows(list, i == 0));
    if entry.pressable() {
        let heir = heir();
        rows = rows.into_iter().map(|row| row.focus_return(heir.as_str())).collect();
    }
    rows
}

/// What stands over the entries that follow it.
fn heading(u: &Ui, list: &str, entry: &Entry) -> El {
    let words = text(&entry.title).key("heading").role("heading").level(3).font(type_::SECTION);
    let line = row().key(safe(&format!("{list} {}", entry.key))).w_full().h(HEADING).px(ROW_PAD).pb(space::S2);
    line.items_end().child(words.color(u.p.t.text_secondary))
}

impl Line<'_> {
    /// Marks a row that a search has led to.
    fn sought(&self, key: &str, row: El) -> El {
        if self.u.s.arrival.sought.as_deref() == Some(key) { row.fill(self.u.p.selected) } else { row }
    }

    /// The only row of an entry that is a slider by itself.
    fn only_slider(&self) -> Option<El> {
        let slide = self.entry.slide.as_ref().filter(|slide| slide.label.is_empty())?;
        let icon = self.entry.mark.as_ref().map(|of| mark(self.u, of));
        let explained = self.entry.explains.then_some(&*self.entry.detail);
        Some(slide_row(self.u, &safe(&self.key), slide, (self.title, icon), (&self.about, explained), &self.progress))
    }

    /// The row with its name.
    fn row(&self, list: &str) -> El {
        let (u, entry, own) = (self.u, self.entry, safe(&self.key));
        let offers = self.offers();
        // With nothing else to press, the row is the switch, as that of a setting is. Beside a button, a
        // miss would switch something.
        let troubled = entry.alert && entry.value.is_empty();
        let whole = entry.switch.is_some()
            && entry.buttons.is_empty()
            && entry.picks.is_empty()
            && !entry.has_more()
            && !troubled;
        let switch = self.switch();
        let control = self.control(&offers, switch.as_ref(), whole);
        let moving = self.moving(list);
        let icon = entry.mark.as_ref().map(|of| mark(u, of));
        let icon = match &moving {
            Some(moving) => icon.map(|icon| moving.handle(u, self.at, icon)),
            None => icon,
        };
        let row = if troubled {
            let words = (self.title, &*entry.detail);
            problem_row(u.p, &own, icon, words, self.beside.typed, &self.progress, control)
        } else if entry.explains {
            setting_row(u.p, &own, self.title, &entry.detail, &self.progress, control)
        } else {
            let (shown, code) = self.words(icon.is_some());
            let words = (self.title, &*entry.detail, &*shown, code);
            // The keys of a shortcut have a letter, and not its name.
            let only_keys = !entry.keys.is_empty() && pages::only_keys(self.beside.typed).is_some();
            let typed = if only_keys { "" } else { self.beside.typed };
            item_row(u, &own, icon, words, typed, &self.progress, (control, whole))
        };
        let row = self.sought(&self.key, row);
        let row = match &switch {
            Some(switch) if whole => u.served(&own, self.flips(row, &own, switch)),
            _ => row,
        };
        let row = kit::about(u, &own, offers, row);
        match moving {
            Some(moving) => self.moved(&moving, own, row),
            None => row,
        }
    }

    /// What can be done with it, and copied of it.
    fn offers(&self) -> Vec<Offering> {
        let (entry, does) = (self.entry, acts(self.u, &self.key, self.entry));
        let (what, other) = entry.copied();
        // A value is copied as it is.
        let other = if entry.copies.is_empty() { bare(other) } else { other.into() };
        // Whoever looks one up or types it into a terminal needs its name as it is.
        let copied = (entry.title.as_str(), (what, &*other));
        let offers = match entry.docks {
            _ if entry.moves => kit::dock_offers(self.u, (&entry.key, self.at, self.movable.len()), copied, does),
            true => kit::app_offers(self.u, &entry.key, copied, does),
            false => kit::entry_offers(copied, does),
        };
        if entry.hides() { kit::hiding(offers, &entry.copies) } else { offers }
    }

    /// As it was flipped, and not only once that is done.
    fn switch(&self) -> Option<Switch> {
        let (what, on, flip) = self.entry.switch.as_ref()?;
        Some(match self.u.s.metrics.asked(flip).map(Call::turns_on) {
            Some(now) if now != *on => Switch { what, on: now, flip: flip.opposite() },
            _ => Switch { what, on: *on, flip: flip.clone() },
        })
    }

    /// Has an element flip the switch.
    fn flips(&self, e: El, key: &str, switch: &Switch) -> El {
        let (own, flip, of) = (key.to_string(), switch.flip.clone(), self.name.clone());
        // Only on the way that it asks about.
        let asks = self.entry.asks.clone().filter(|b| matches!(&b.does, Does::Run(call) if *call == flip));
        let flip = move |s: &mut AppState| {
            s.note_focus(Some(&own));
            match &asks {
                Some(asks) => ask_first(s, &of, asks),
                None => s.run(&flip),
            }
        };
        switchable(e, self.u.p, &called(switch.what, &self.name), switch.on, flip).description(self.about.clone())
    }

    /// The rows that can change places with it.
    fn moving(&self, list: &str) -> Option<Moving> {
        self.entry.moves.then(|| {
            let keys = self.movable.iter().map(|id| safe(&format!("{list} {id}"))).collect();
            let all: Vec<String> = self.movable.iter().map(|id| id.to_string()).collect();
            Moving::of(self.u, keys, move |s: &mut AppState, at, to| s.move_app(&all[at], to))
        })
    }

    /// The row at the place that it has while one of them is dragged. The keyboard moves it, too.
    fn moved(&self, moving: &Moving, own: String, row: El) -> El {
        self.u.lines.replace(moving.lines.clone());
        let (at, id) = (self.at, self.entry.key.clone());
        let row = row.on_key(by_keys(move |s, by, tx| {
            if let Some(to) = at.checked_add_signed(by) {
                s.move_app(&id, to);
                tx.scroll_into_view(own.clone());
            }
        }));
        let said = self.u.s.hand.moved_app.as_ref().filter(|(id, _)| *id == self.entry.key);
        let said = said.map(|(_, said)| said.clone()).unwrap_or_default();
        moving.place(self.u.p, at, row.child(heard(said)))
    }

    /// A row for each picker if there are several, and one for a slider. Who searched for one is led to the `first`
    /// entry's.
    fn more_rows(&self, list: &str, first: bool) -> Vec<El> {
        let (u, entry) = (self.u, self.entry);
        let picks = if entry.picks.len() > 1 { &entry.picks[..] } else { &[] };
        let picks = picks.iter().map(|one| {
            let key = if first { format!("{list} {}", one.label) } else { format!("{} {} row", self.key, one.label) };
            self.sought(&key, setting_row(u.p, &safe(&key), one.label, "", &Progress::default(), self.pick(one)))
        });
        let slide = entry.slide.iter().map(|slide| {
            let metric = slide.lever.metric.name();
            let key = if first { metric.to_string() } else { format!("{metric} {}", slide.lever.item) };
            let row = slide_row(u, &safe(&key), slide, (&self.name, None), (&self.about, None), &Progress::default());
            self.sought(&key, row)
        });
        picks.chain(slide).collect()
    }
}

/// A switch as it is shown.
struct Switch {
    /// What it switches, or "" if that is the entry.
    what: &'static str,
    on: bool,
    /// What it does when it is pressed.
    flip: Call,
}

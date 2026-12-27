//! The value of an entry and how much room it takes.

use rune::tok::space;
use rune::{El, row};

use super::Line;
use super::beside::{AMOUNT, Beside, VALUE_ROOM};
use crate::state::safe;
use crate::theme::type_;
use crate::ui::kit::{marked, value_box, value_within};

impl Line<'_> {
    pub(super) fn value(&self) -> Option<El> {
        let (u, entry, beside) = (self.u, self.entry, self.beside);
        if entry.value.is_empty() {
            return None;
        }
        let shown = beside.value_of(u, entry);
        let color = if entry.alert { u.p.danger } else { u.p.t.text_secondary };
        let words = (&*entry.value, &*shown, &*entry.exact);
        let newer = Some(&entry.newer).filter(|newer| !newer.is_empty());
        let newer = newer.and_then(|newer| entry.value.len().checked_sub(newer.len()));
        let value = value_within(u, &safe(&self.key), words, !entry.version, newer, beside.typed).color(color);
        let value = told(value, beside.names[0], &entry.value);
        let room = VALUE_ROOM - if entry.amount.is_some() { AMOUNT + space::S2 } else { 0.0 };
        let after = match entry.exact.is_empty() && !beside.both {
            false => beside.room_after(entry),
            // Further from a button than buttons are from each other, as in lists that are compared.
            true if entry.amount.is_none() && entry.level.is_none() && Beside::buttons_of(entry) > 0.0 => space::S2,
            true => 0.0,
        };
        Some(value_box(value).max_w(room).mr(after))
    }

    pub(super) fn amount(&self) -> Option<El> {
        let amount = self.entry.amount.as_ref()?;
        let words = marked(self.u.p, amount, self.beside.typed, 1).key("words").font(type_::VALUE);
        let words = told(words.color(self.u.p.t.text_secondary), self.beside.names[1], amount);
        let place = row().key("amount-box").w(AMOUNT).justify_end().children((!amount.is_empty()).then_some(words));
        Some(place.mr(self.beside.room_after(self.entry)))
    }
}

/// Says what stands over the values of a list, for whoever hears a row and not what is over it.
fn told(words: El, column: Option<&str>, value: &str) -> El {
    // "1 crash" and "2 crashes" say what they are, below "Crashes".
    let counts = |column: &str| {
        let last = value.rsplit(' ').next().unwrap_or_default();
        !last.is_empty() && column.to_lowercase().starts_with(last)
    };
    match column.filter(|column| !counts(column)) {
        Some(column) => words.label(format!("{column}: {value}")),
        None => words,
    }
}

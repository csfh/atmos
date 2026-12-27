//! The settings of an entry that have rows of their own under it.

use rune::El;

use super::Line;
use super::slide::slide_row;
use crate::state::{safe, setting_key};
use crate::ui::kit::{Progress, setting_row};

impl Line<'_> {
    /// A row for each menu if there are several, and one for a slider.
    pub(super) fn rows_under(&self) -> Vec<El> {
        let (u, entry) = (self.u, self.entry);
        let key = |label: &str| setting_key(self.list, entry, label);
        let picks = if entry.picks.len() > 1 { &entry.picks[..] } else { &[] };
        let picks = picks.iter().map(|one| {
            let key = key(&one.label);
            let row = setting_row(u.p, &safe(&key), &one.label, "", &Progress::default(), self.pick(one));
            self.sought(&key, row)
        });
        let slide = entry.slide.iter().map(|slide| {
            let key = key(&slide.label);
            let named = (&*self.name, None);
            let row = slide_row(u, &safe(&key), slide, named, (&self.about, None), &Progress::default());
            self.sought(&key, row)
        });
        picks.chain(slide).collect()
    }
}

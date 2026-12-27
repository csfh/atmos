//! How a change is going, told in the row it was made in.

use rune::El;

use crate::feed::Work;
use crate::theme::{Paint, type_};
use crate::ui::kit::Ui;
use crate::ui::kit::editing::copyable;
use crate::ui::kit::surfaces::gives_way;
use crate::ui::kit::words::{bare, prose_to_copy};

/// How a change is going, and where a row is told. The default is for a row that only shows something.
#[derive(Default)]
pub struct Progress<'a> {
    /// Whether the row can be changed at all.
    pub(super) changes: bool,
    pub(super) now: Option<&'a Work>,
    /// How it went, once the focus has moved on: see [`Focus::known`](crate::state::Focus::known).
    known: Option<&'a Work>,
    /// What to do meanwhile, if that is more than wait.
    pub(super) says: Option<&'a str>,
    /// What a control may take of a row on a narrow page.
    room: Option<f32>,
    /// How wide the line under the name is, where that is narrow.
    pub(super) line: Option<f32>,
}

impl<'a> Progress<'a> {
    /// Of a row whose control is this wide, which leaves its hint little room on a narrow page. The lines
    /// of the hint are about equally long then.
    pub fn beside(self, u: &Ui, taken: f32) -> Progress<'a> {
        Progress { line: u.narrow().then(|| u.name_beside(taken)), ..self }
    }

    /// Of all changes with these keys.
    pub fn of(u: &Ui<'a>, keys: impl IntoIterator<Item = impl AsRef<str>>) -> Progress<'a> {
        let s = u.s;
        let mut progress =
            Progress { changes: true, room: u.narrow().then(|| u.left_beside(0.0)), ..Progress::default() };
        for key in keys {
            let key = key.as_ref();
            let (now, known) = (s.feed.work(key), s.focus.known.get(key));
            progress.now = progress.now.filter(|now| **now == Work::Busy).or(now).or(progress.now);
            progress.known = known.or(progress.known);
            progress.says = progress.says.or_else(|| s.stage(key));
        }
        progress
    }

    pub fn busy(&self) -> bool {
        matches!(self.now, Some(Work::Busy))
    }

    /// What a screen reader adds to the name of a row's control: how its last change went, or
    /// else the hint. Both stand beside the control, where the focus doesn't come.
    pub fn about(&self, hint: &str) -> String {
        bare(self.known.and_then(|known| known.trouble().or(known.said())).unwrap_or(hint))
    }

    /// What a control may take of the row, if why it failed is too much to say beside one: on a narrow
    /// page that would be a pillar of a word or two a line. It goes below both then.
    pub(super) fn below(&self) -> Option<f32> {
        // Two lines beside a slider.
        const BESIDE: f32 = 270.0;
        let why = self.now?.trouble()?;
        self.room.filter(|_| rune::text::advance(&bare(why), type_::HINT) > BESIDE)
    }

    /// What to say in place of a row's hint.
    pub(super) fn line(&self, p: Paint, key: &str) -> Option<El> {
        let now = self.now?;
        let (said, color) = match now {
            Work::Busy => (self.says?, p.accent_text),
            Work::Failed(why, _) => (why.as_str(), p.danger),
            Work::Done(_) => match now.trouble() {
                Some(why) => (why, p.warn),
                None => (now.said()?, p.ok),
            },
        };
        let line = prose_to_copy(said).font(type_::HINT).color(color).wrap_anywhere();
        // To look an error up, or send it to somebody.
        let line = copyable(p, &format!("{key} outcome"), &bare(said), line);
        Some(line.live_region(rune::LiveRegion::Polite).transition(gives_way()))
    }
}

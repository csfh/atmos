//! How a change is going, told in the row it was made in.

use rune::El;

use crate::metrics::{Action, Work};
use crate::phrases::{bare, sentence};
use crate::theme::{Paint, type_};
use crate::ui::kit::Ui;
use crate::ui::kit::editing::copyable;
use crate::ui::kit::surfaces::gives_way;
use crate::ui::kit::words::prose_to_copy;

/// How a change is going, and where a row is told. The default is for a row that only shows something.
#[derive(Default)]
pub struct Progress<'a> {
    /// Whether the row can be changed at all.
    pub(super) changes: bool,
    pub(super) now: Option<&'a Work>,
    /// How it went, once the focus has moved on: see [`Focus::known`](crate::state::Focus::known).
    known: Option<&'a Work>,
    /// What to do meanwhile, if that is more than wait.
    pub(super) says: Option<&'static str>,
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
            let (now, known) = (s.metrics.work(key.as_ref()), s.focus.known.get(key.as_ref()));
            progress.now = progress.now.filter(|now| **now == Work::Busy).or(now).or(progress.now);
            progress.known = known.or(progress.known);
            if key.as_ref() == Action::AudioTestMicrophone.name() {
                progress.says = s.listening.map(|(_, plays)| if plays { "Playing it back…" } else { "Speak now…" });
            }
        }
        progress
    }

    pub fn busy(&self) -> bool {
        matches!(self.now, Some(Work::Busy))
    }

    /// What a screen reader adds to the name of a row's control: how its last change went, or
    /// else the hint. Both stand beside the control, where the focus doesn't come.
    pub fn about(&self, hint: &str) -> String {
        match self.known {
            Some(Work::Failed(reason, _)) => bare(&sentence(reason)),
            Some(Work::Partly(said)) => bare(said),
            Some(Work::Done(said)) if !said.is_empty() => bare(said),
            _ => bare(hint),
        }
    }

    /// What a control may take of the row, if why it failed is too much to say beside one: on a narrow
    /// page that would be a pillar of a word or two a line. It goes below both then.
    pub(super) fn below(&self) -> Option<f32> {
        // Two lines beside a slider.
        const BESIDE: f32 = 270.0;
        let Some(Work::Failed(reason, _) | Work::Partly(reason)) = self.now else { return None };
        self.room.filter(|_| rune::text::advance(&bare(&sentence(reason)), type_::HINT) > BESIDE)
    }

    /// What to say in place of a row's hint.
    pub(super) fn line(&self, p: Paint, key: &str) -> Option<El> {
        let (said, color) = match self.now? {
            Work::Busy => (self.says?.to_string(), p.accent_text),
            Work::Failed(reason, _) => (sentence(reason), p.danger),
            Work::Partly(said) => (said.clone(), p.warn),
            Work::Done(said) if !said.is_empty() => (said.clone(), p.ok),
            _ => return None,
        };
        let line = prose_to_copy(&said).font(type_::HINT).color(color).wrap_anywhere();
        // To look an error up, or send it to somebody.
        let line = copyable(p, &format!("{key} outcome"), &bare(&said), line);
        Some(line.live_region(rune::LiveRegion::Polite).transition(gives_way()))
    }
}

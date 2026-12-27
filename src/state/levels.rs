//! Levels: sliders, and what they are being moved to.

use atmos_protocol::view::{Pick, Slide};

use super::{AppState, safe};

/// The key of a slider.
pub fn slider_key(slide: &Slide) -> String {
    safe(&format!("{}-slider", slide.does.key))
}

/// A slider that keys move, and where to.
#[derive(Clone, PartialEq, Debug)]
pub struct Nudged {
    pub slide: Slide,
    pub to: f64,
    /// Whether that is set already.
    pub set: bool,
    /// When the keys count as done, on Rune's clock. The next frame sets that.
    pub until: Option<f64>,
}

/// A setting whose choices are gone through, as with an arrow key that is held.
#[derive(Clone, PartialEq, Debug)]
pub struct Picked {
    /// The first of them, which is set already.
    pub first: String,
    pub pick: Pick,
    /// When that counts as done, on Rune's clock. The next frame sets that.
    pub until: Option<f64>,
}

impl AppState {
    /// Chooses one of a few for a setting. As with [`AppState::nudge`] the first is set at once, and of
    /// those that follow it closely only the last.
    pub fn pick(&mut self, pick: &Pick, value: &str) {
        if self.feed.picked(pick) == value {
            return;
        }
        let call = pick.call(value);
        if let Some(picked) = self.hand.picked.as_mut().filter(|had| had.pick.does.key == pick.does.key) {
            picked.until = None;
            self.feed.foresee(call);
            return;
        }
        self.settle_nudge();
        self.run(&call);
        self.hand.picked = Some(Picked { first: value.into(), pick: pick.clone(), until: None });
    }

    /// Moves a slider by a key. The first step is set at once. Those that follow it closely, as from
    /// a key that is held down, are set together when they end: each can take the machine a moment.
    pub fn nudge(&mut self, slide: &Slide, to: f64) {
        match &mut self.hand.nudged {
            Some(nudged) if nudged.slide.does.key == slide.does.key => {
                (nudged.set, nudged.to, nudged.until) = (nudged.set && nudged.to == to, to, None);
            }
            _ => {
                self.settle_nudge();
                self.set_level(slide, to);
                self.hand.nudged = Some(Nudged { slide: slide.clone(), to, set: true, until: None });
            }
        }
    }

    pub fn set_level(&mut self, slide: &Slide, to: f64) {
        self.run(&slide.call(to));
    }

    /// Sets what the keys left to be set.
    pub fn settle_nudge(&mut self) {
        if let Some(picked) = self.hand.picked.take()
            && let Some(call) = self.feed.take_foreseen()
            && call != picked.pick.call(&picked.first)
        {
            self.run(&call);
        }
        if let Some(Nudged { slide, to, set: false, .. }) = self.hand.nudged.take() {
            self.set_level(&slide, to);
        }
    }

    /// Where a slider is while it is moved, before that is set.
    pub fn moved(&self, slide: &Slide) -> Option<f64> {
        self.moved_of(&slide.does.key)
    }

    /// The same for the slider of the setting with this name.
    pub fn moved_of(&self, setting: &str) -> Option<f64> {
        let nudged = self.hand.nudged.as_ref().map(|n| (&n.slide, n.to));
        let dragged = self.hand.drag.as_ref().map(|(of, to)| (of, *to));
        dragged.or(nudged).filter(|(of, _)| of.does.key == setting).map(|(_, to)| to)
    }
}

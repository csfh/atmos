//! What the log says about displays, and setting them back.

use crate::arrange;
use crate::metrics::{Action, Call, DisplaysConnectedRow, DisplaysLightRow};
use crate::pages::lists::look::{display_name, mode_name};
use crate::state::AppState;

/// What the log says about a display: `Dell U2720Q: 1.5× → 2×`.
pub(super) struct OfDisplay<'a> {
    pub(super) display: &'a str,
    pub(super) was: &'a str,
    pub(super) now: &'a str,
}

impl OfDisplay<'_> {
    pub(super) fn read(text: &str) -> Option<OfDisplay<'_>> {
        let (display, change) = text.rsplit_once(": ")?;
        let (was, now) = change.split_once(" → ")?;
        Some(OfDisplay { display, was, now })
    }

    /// What makes it as it was, if that display is still there and can be so.
    pub(super) fn back(&self, s: &AppState, action: Action) -> Option<Call> {
        let all = s.metrics.table::<DisplaysConnectedRow>();
        if action == Action::DisplaysArrange {
            return arrange::is(self.was, &all).map(|_| arrange::again(self.was));
        }
        let display = all.iter().find(|d| d.on && display_name(d, &all) == self.display)?;
        let offered = || display.scales.split(' ').any(|scale| Some(scale) == self.was.strip_suffix('×'));
        self.call(display, action).filter(|_| action != Action::DisplaysSetScale || offered())
    }

    fn call(&self, display: &DisplaysConnectedRow, action: Action) -> Option<Call> {
        let call = Call::new(action).with("display", display.name.clone());
        let bare = |unit: char| self.was.strip_suffix(unit);
        Some(match action {
            Action::DisplaysSetBrightness => call.with("brightness", bare('%')?.parse::<f64>().ok()?),
            Action::DisplaysSetScale => call.with("scale", bare('×')?),
            Action::DisplaysSetRotation => call.with("rotation", bare('°')?),
            Action::DisplaysSetMode => {
                call.with("mode", display.modes.split(' ').find(|mode| mode_name(mode) == self.was)?)
            }
            _ => return None,
        })
    }
}

/// What can be changed of a single display, in the order to set it back: which scales there are
/// depends on the resolution.
const OF_DISPLAYS: [(Action, &str); 4] = [
    (Action::DisplaysSetMode, "resolution"),
    (Action::DisplaysSetRotation, "rotation"),
    (Action::DisplaysSetScale, "scale"),
    (Action::DisplaysSetBrightness, "brightness"),
];

/// A setting of one display that was changed, in the words of the log.
#[derive(serde::Deserialize)]
pub struct DisplayChanged {
    pub(in crate::pages::lists) name: String,
    #[serde(rename = "of")]
    pub(in crate::pages::lists) display: String,
    pub(in crate::pages::lists) was: String,
    pub(in crate::pages::lists) now: String,
}

/// What sets displays back that still are as they were made, and what to say of it. Then what to say
/// of those that can't be reached.
pub fn displays_back(
    changed: &[DisplayChanged],
    all: &[DisplaysConnectedRow],
    light: &[DisplaysLightRow],
) -> (Vec<(String, Call)>, Vec<String>) {
    let (mut backs, mut gone) = (Vec::new(), Vec::new());
    for (action, what) in OF_DISPLAYS {
        for c in changed.iter().filter(|c| c.name == action.name() && c.was != c.now) {
            let title = &c.display;
            let Some(display) = all.iter().find(|d| d.on && display_name(d, all) == *title) else {
                gone.push(format!("{title} is not connected, so its {what} can't be set back to {}.", c.was));
                continue;
            };
            let percent = |text: &str| text.strip_suffix('%').and_then(|v| v.parse::<f64>().ok());
            let (now, same) = match action {
                Action::DisplaysSetMode => (mode_name(&display.mode), false),
                Action::DisplaysSetRotation => (format!("{}°", display.rotation), false),
                Action::DisplaysSetScale => (format!("{}×", display.scale), false),
                _ => {
                    let Some(v) = light.iter().find(|l| l.name == display.name).map(|l| l.brightness) else { continue };
                    // A display may round what it is given.
                    let near = |text: &str| percent(text).is_some_and(|there| (there - v).abs() <= 2.0);
                    (format!("{v}%"), near(&c.now) && !near(&c.was))
                }
            };
            if !same && now != c.now {
                continue;
            }
            let change = OfDisplay { display: title, was: &c.was, now: &c.now };
            if let Some(call) = change.call(display, action) {
                backs.push((format!("set the {what} of {title} back from {now} to {}", c.was), call));
            }
        }
    }
    // Last, as they have to fit together.
    for c in changed.iter().filter(|c| c.name == Action::DisplaysArrange.name() && c.was != c.now) {
        match arrange::is(&c.now, all) {
            Some(true) => {
                let how = arrange::told(&c.was, all).unwrap_or_default();
                backs.push((format!("arrange the displays as before: {how}"), arrange::again(&c.was)));
            }
            Some(false) => {}
            None => gone.push("The displays are not the same ones, so they can't be arranged as before.".into()),
        }
    }
    (backs, gone)
}

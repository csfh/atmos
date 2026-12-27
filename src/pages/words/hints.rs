//! What stands below the name of a setting, or in the place of what isn't there.

use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric};
use crate::pages::{Button, Item, of};
use crate::phrases::raised;

/// What the row of a setting says below its name.
pub fn hint(metric: Metric) -> &'static str {
    let items = Hub::ALL.iter().flat_map(|&hub| of(hub)).flat_map(|section| section.items);
    let hint = |item: &'static Item| match item {
        Item::Set(of, _, hint) if *of == metric => Some(*hint),
        _ => None,
    };
    items.filter_map(hint).next().unwrap_or_default()
}

/// Whether its text may be left empty, which its hint then says the meaning of.
pub fn may_be_empty(metric: Metric) -> bool {
    matches!(metric, Metric::BarWeatherLocation | Metric::FilmAudioLanguages | Metric::FilmSubtitleLanguages)
}

/// Whether its text is where a folder is, which nobody should have to type.
pub fn is_folder(metric: Metric) -> bool {
    matches!(metric, Metric::CaptureScreenshotFolder | Metric::CaptureRecordingFolder)
}

/// The button that opens such a folder, and what that is called.
pub fn opens(metric: Metric) -> Option<(Button, &'static str)> {
    let (recordings, about) = match metric {
        Metric::CaptureScreenshotFolder => (false, "Screenshots folder"),
        Metric::CaptureRecordingFolder => (true, "Recordings folder"),
        _ => return None,
    };
    let call = Call::new(Action::CaptureOpenFolder).with("recordings", recordings);
    Some((Button::run("Open", call), about))
}

/// Why something isn't there. Most reasons say it all: "No battery", "Night light is off". What names a
/// program or a file is about how it was looked for, and doesn't.
pub fn absent(reason: &str) -> String {
    let within = ["Atmos service", "no such file", "doesn't exist", "is not installed", "is not running"];
    if within.iter().any(|part| reason.contains(part)) {
        return format!("Not available: {reason}");
    }
    raised(reason)
}

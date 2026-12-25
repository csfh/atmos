//! What a value in the log is called.

use crate::metrics::{AppsInstalledRow, Kind, Metric, Reading, State, Value};
use crate::pages::write;
use crate::state::AppState;

/// What a value is called where it is chosen.
pub fn named(s: &AppState, metric: Metric, value: &Value) -> String {
    match value {
        Value::Text(text) if metric.kind() == Kind::Choice => option_name(s.metrics.get(metric), metric, text),
        Value::Text(ids) if metric == Metric::DockApps => {
            let apps = s.metrics.table::<AppsInstalledRow>();
            let name = |id: &str| apps.iter().find(|app| app.id == id).map_or(id.to_string(), |app| app.name.clone());
            if ids.is_empty() { "No apps".into() } else { ids.split(", ").map(name).collect::<Vec<_>>().join(", ") }
        }
        _ => write(metric, value),
    }
}

/// What an option in the log is called. What a menu offers is known only once its page was open.
pub fn option_name(reading: &Reading, metric: Metric, value: &str) -> String {
    if let Some(option) = reading.options.iter().find(|option| option.value == value) {
        return option.label.clone();
    }
    let words = |slug: &str| {
        let words = slug.split(['-', '_', ' ']).filter(|word| !word.is_empty());
        words.map(crate::pages::capital).collect::<Vec<_>>().join(" ")
    };
    match metric {
        Metric::AppearanceWallpaper => {
            let stem = std::path::Path::new(value).file_stem().map_or(value.into(), |stem| stem.to_string_lossy());
            // Themes number theirs, for the order.
            let name = stem.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['-', '_']);
            words(if name.is_empty() { &stem } else { name })
        }
        // The city, as in the menu.
        Metric::SystemTimezone => value.rsplit('/').next().unwrap_or(value).replace('_', " "),
        Metric::AppearanceTheme
        | Metric::DefaultsBrowser
        | Metric::DefaultsTerminal
        | Metric::DefaultsEditor
        | Metric::DefaultsAgent => words(value),
        _ => write(metric, &Value::Text(value.into())),
    }
}

/// Whether something that was chosen can't be chosen again, such as a headset that is unplugged. Before the menu
/// of a setting has been read, nobody knows.
pub(super) fn gone(s: &AppState, metric: Metric, value: &Value) -> bool {
    let (Value::Text(value), now) = (value, s.metrics.get(metric)) else { return false };
    // Somebody's own format isn't in the menu, and can be used again.
    let own = matches!(metric, Metric::BarClock | Metric::BarClockSide);
    let known = now.state == State::Ok && !now.options.is_empty();
    known && !own && metric.kind() == Kind::Choice && !now.options.iter().any(|option| option.value == *value)
}

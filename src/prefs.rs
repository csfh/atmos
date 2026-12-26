//! What the window remembers about itself. Settings of the machine are not here: those are read
//! from the machine every time.

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::metrics::Metric;
use crate::paths;
use crate::state::Span;

/// The room a list takes: its rows, and how high they are together, without the lines between them.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Room {
    pub rows: usize,
    pub height: f32,
    /// Which of its rows are one line high, a bit for each from the first. A long list shows fewer rows than
    /// there are bits.
    #[serde(default)]
    pub low: u32,
}

impl Room {
    /// Of a list that isn't there at all. One without rows has a line that says so.
    pub const NONE: Room = Room { rows: 0, height: 0.0, low: 1 };
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The favorite pages when the window was last open, by slug, so it opens with them. atmosd has them, and takes
    /// over what an older Atmos kept only here.
    pub favorites: Vec<String>,
    /// The theme's colors when the window was last open, so it opens in them.
    pub colors: Vec<(String, String)>,
    /// The desktop's text size then, so it opens as large.
    pub text_size: Option<f64>,
    /// How round the desktop's windows were.
    pub rounding: Option<f64>,
    /// The room each list took when its page was last open, so it is kept while the list is read.
    pub lists: BTreeMap<String, Room>,
    /// What this machine didn't have the last time, by metric, and why.
    pub missing: BTreeMap<String, String>,
    /// How far back the charts go, by its label.
    span: String,
    /// The lists that are in the other of their two orders, by table.
    turned: Vec<String>,
    /// The sidebar only has icons, also where there is room for the names.
    pub folded: bool,
    /// Never written, as in a test.
    #[serde(skip)]
    unsaved: bool,
}

impl Prefs {
    /// Prefs that stay in memory.
    pub fn unsaved() -> Prefs {
        Prefs { unsaved: true, ..Prefs::default() }
    }

    /// Reads the file. Without one, or with one that makes no sense, everything is unset.
    pub fn load() -> Prefs {
        let text = paths::window().and_then(|file| fs::read_to_string(file).ok());
        text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    fn save(&self) -> Result<(), String> {
        if self.unsaved {
            return Ok(());
        }
        let file = paths::window().ok_or("HOME is not set")?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let new = file.with_extension("new");
        file.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&new, text + "\n"))
            .and_then(|()| fs::rename(&new, &file))
            .map_err(|e| e.to_string())
    }

    /// How the charts and the lists were last looked at. What a later Atmos no longer has is left out.
    pub fn views(&self) -> (Span, Vec<(Metric, usize)>) {
        let span = Span::ALL.into_iter().find(|span| span.label() == self.span).unwrap_or_default();
        let order = |kept: &String| {
            // Once there were only two, and the name of a list stood for the other one.
            let (table, order) = kept.split_once(' ').unwrap_or((kept, "1"));
            Some((Metric::from_name(table)?, order.parse().ok()?))
        };
        (span, self.turned.iter().filter_map(order).collect())
    }

    pub fn remember_views(&mut self, span: Span, turned: &[(Metric, usize)]) {
        if self.views() != (span, turned.to_vec()) {
            self.span = span.label().into();
            self.turned = turned.iter().map(|(table, order)| format!("{} {order}", table.name())).collect();
            let _ = self.save();
        }
    }

    /// Folds the sidebar to icons, or opens it again. It matters little when that isn't saved.
    pub fn fold(&mut self) {
        self.folded = !self.folded;
        let _ = self.save();
    }

    /// Remembers the favorites, by slug.
    pub fn remember_favorites(&mut self, favorites: Vec<String>) {
        if self.favorites != favorites {
            self.favorites = favorites;
            let _ = self.save();
        }
    }

    /// Remembers the theme's colors. It matters little when that fails.
    pub fn remember_colors(&mut self, colors: Vec<(String, String)>) {
        if self.colors != colors {
            self.colors = colors;
            let _ = self.save();
        }
    }

    pub fn remember_text_size(&mut self, size: f64) {
        if self.text_size != Some(size) {
            self.text_size = Some(size);
            let _ = self.save();
        }
    }

    pub fn remember_rounding(&mut self, px: f64) {
        if self.rounding != Some(px) {
            self.rounding = Some(px);
            let _ = self.save();
        }
    }

    /// Remembers which of these the machine doesn't have.
    pub fn remember_missing(&mut self, read: impl Iterator<Item = (Metric, Option<String>)>) {
        let mut changed = false;
        for (metric, missing) in read {
            let had = self.missing.get(metric.name());
            if had != missing.as_ref() {
                changed = true;
                match missing {
                    Some(why) => self.missing.insert(metric.name().into(), why),
                    None => self.missing.remove(metric.name()),
                };
            }
        }
        if changed {
            let _ = self.save();
        }
    }

    pub fn remember_lists(&mut self, lists: Vec<(String, Room)>) {
        let mut changed = false;
        for (key, room) in lists {
            changed |= self.lists.insert(key, room) != Some(room);
        }
        if changed {
            let _ = self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_are_remembered() {
        let mut prefs = Prefs::unsaved();
        assert_eq!(prefs.views(), (Span::Day, vec![]));
        prefs.remember_views(Span::Month, &[(Metric::SoftwarePackages, 1)]);
        let text = serde_json::to_string(&prefs).unwrap();
        let again: Prefs = serde_json::from_str(&text).unwrap();
        assert_eq!(again.views(), (Span::Month, vec![(Metric::SoftwarePackages, 1)]));
        // From another Atmos, and from before there were any.
        let other: Prefs =
            serde_json::from_str(r#"{"favorites": ["bar"], "span": "Year", "turned": ["gone", "services.user 2", "software.packages", "system.processes x"]}"#).unwrap();
        let known = vec![(Metric::ServicesUser, 2), (Metric::SoftwarePackages, 1)];
        assert_eq!(other.views(), (Span::Day, known));
        assert_eq!(other.favorites, ["bar"]);
    }
}

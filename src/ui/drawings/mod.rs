//! The parts of a page that are more than a row.

mod accents;
mod arrangement;
mod choices;
mod desktop;
mod favorites;
mod icon_sets;
mod machine;
mod memory;
mod quick;
mod themes;
mod threads;
mod vitals;
mod wallpapers;

use rune::tok::TextStyle;
use rune::{Color, El, el, text};

pub use accents::accents;
pub use arrangement::arrangement;
pub use themes::shades;

use crate::metrics::Metric;
use crate::pages::{self, Drawing};
use crate::state::{AppState, Span};
use crate::theme::Paint;
use crate::ui::kit::{Ui, segmented, skeleton_line};
use crate::ui::page::{remark, wellness_row};
use desktop::desktop;
use favorites::favorites;
use icon_sets::icon_sets;
use machine::machine;
use memory::memory;
use quick::quick;
use themes::themes;
use threads::threads;
use vitals::vitals;
use wallpapers::wallpapers;

const UNKNOWN: &str = "—";

pub fn draw(u: &Ui, drawing: Drawing) -> El {
    match drawing {
        Drawing::Vitals => vitals(u),
        // A row of the page.
        Drawing::Wellness => wellness_row(u),
        Drawing::Quick => quick(u),
        Drawing::Favorites => favorites(u),
        Drawing::Threads => threads(u),
        Drawing::Memory => memory(u),
        Drawing::Span => span(u),
        Drawing::Desktop => desktop(u),
        Drawing::Themes => themes(u),
        Drawing::Wallpapers => wallpapers(u),
        Drawing::IconSets => icon_sets(u),
        Drawing::Accents => accents(u),
        Drawing::Machine => machine(u),
        // It may not be there.
        Drawing::Arrangement => arrangement(u).unwrap_or_else(|| el().key("one-display")),
    }
}

/// A metric as text, or a dash while there is none.
fn shown(u: &Ui, metric: Metric) -> String {
    u.s.metrics.value(metric).map_or(UNKNOWN.into(), |v| pages::write(metric, v))
}

/// A metric as text, or None while it is being read.
fn read(u: &Ui, metric: Metric) -> Option<String> {
    (!u.reading(metric)).then(|| shown(u, metric))
}

/// A line for a drawing: `text`, unless the metric has something to say about itself. None while
/// it is being read.
fn caption(u: &Ui, metric: Metric, text: String) -> Option<String> {
    (!u.reading(metric)).then(|| remark(u.s.metrics.get(metric)).unwrap_or(text))
}

/// `said` in `font`, or a placeholder `w` wide in its place.
fn line(p: Paint, key: &str, said: Option<String>, font: TextStyle, color: Color, w: f32) -> El {
    match said {
        None => skeleton_line(p, key, font, w),
        Some(said) => text(said).key(key).font(font).color(color),
    }
}

/// How far back the charts of a section go.
pub fn span(u: &Ui) -> El {
    const WIDTH: f32 = 179.0;
    let options = Span::ALL.map(|span| crate::metrics::Offered::new(span.label(), span.label()));
    let choose = |s: &mut AppState, label: &str| {
        s.look_back(Span::ALL.into_iter().find(|span| span.label() == label).unwrap_or_default());
    };
    segmented(u.p, "span", "Time range", &options, u.s.views.span.label(), WIDTH, choose)
}

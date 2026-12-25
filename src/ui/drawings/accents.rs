//! The accent colors for apps.

use rune::color::hex;
use rune::tok::motion;
use rune::{El, Side, Spring, el, row};

use crate::metrics::Metric;
use crate::pages;
use crate::state::AppState;
use crate::ui::kit::{Progress, Ringed, TIP_DELAY, Ui, setting_row, skeleton, tipped, value_row};
use crate::ui::page::remark;

/// GNOME's accents, which apps draw in these.
const ACCENTS: [(&str, &str); 9] = [
    ("blue", "#3584e4"),
    ("teal", "#2190a4"),
    ("green", "#3a944a"),
    ("yellow", "#c88800"),
    ("orange", "#ed5b00"),
    ("red", "#e62d42"),
    ("pink", "#d56199"),
    ("purple", "#9141ac"),
    ("slate", "#6f8396"),
];

/// The accents apps can have, with a ring that glides to the chosen one.
pub fn accents(u: &Ui) -> El {
    const METRIC: Metric = Metric::AppearanceAccent;
    let (s, p) = (u.s, u.p);
    let label = "Accent color";
    let hint = "Used by GTK apps, but not by Atmos.";
    if u.reading(METRIC) {
        return setting_row(p, METRIC.name(), label, hint, &Progress::default(), skeleton(p, "reading", 254.0, 18.0));
    }
    let Some(now) = s.metrics.text(METRIC) else {
        let said = remark(s.metrics.get(METRIC)).unwrap_or_default();
        return value_row(u, METRIC.name(), label, "", &said, false);
    };
    // With the ring as wide as the other controls, so that they begin where those do.
    let (dot, gap, ring) = (18.0, 11.0, 26.0);
    let inset = (ring - dot) / 2.0;
    // Each is pressed up to the next one, and all of them take no more room than their dots and the ring.
    let around = gap / 2.0;
    let mut dots = row().key("swatches").role("radiogroup").label(label).focus_group().motion(motion::SNAPPY);
    dots = dots.my(-around).ml(-around).mr(inset - around);
    if let Some(chosen) = ACCENTS.iter().position(|(name, _)| *name == now) {
        dots = dots.child(
            el().key("ring")
                .size(ring, ring)
                .absolute(chosen as f32 * (dot + gap) + around - inset, around - inset)
                .radius(ring / 2.0)
                .border(2.0, p.accent)
                .lead(Spring::new(0.22, 0.0), Spring::new(0.28, 0.0))
                .a11y_hidden(),
        );
    }
    for (name, color) in ACCENTS {
        let spoken = pages::option_label(METRIC, name);
        let key = format!("accent-{name}");
        let dot = el()
            .key(key.clone())
            .role("radio")
            .label(spoken.clone())
            .checked(name == now)
            .focusable(true)
            .focus_selected(name == now)
            .padding(around)
            .press_scale(0.92)
            .child(
                el().key("dot")
                    // Clear of the ring around the chosen one.
                    .ringed_at(inset, p, &key)
                    .size(dot, dot)
                    .radius(dot / 2.0)
                    .fill(hex(color).unwrap_or(p.accent))
                    .hover(p.t.hover)
                    .a11y_hidden(),
            )
            .on_press(move |s: &mut AppState| s.pick(METRIC, name));
        dots = dots.child(tipped(u, dot, &key, &spoken, (Side::Top, TIP_DELAY)));
    }
    let progress = Progress::of(u, [METRIC.name()]);
    let dots = u.needs_service(METRIC.name(), dots.description(progress.about(hint)));
    setting_row(p, METRIC.name(), label, hint, &progress, dots)
}

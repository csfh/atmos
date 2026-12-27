//! The accent colors that apps can have.

use atmos_protocol::view::{Offered, Pick, Swatches};
use rune::color::hex;
use rune::tok::motion;
use rune::{El, Side, Spring, el, row};

use crate::state::AppState;
use crate::ui::kit::{Progress, Ringed, TIP_DELAY, Ui, setting_row, skeleton, tipped, value_row};

/// How large a color is, how far they are from each other, and how large the ring is around the chosen one: as wide as
/// the other controls, so that they begin where those do.
const DOT: f32 = 18.0;
const GAP: f32 = 11.0;
const RING: f32 = 26.0;

/// How far the ring is from the color in it. Each color can be pressed up to the next one.
const INSET: f32 = (RING - DOT) / 2.0;
const AROUND: f32 = GAP / 2.0;

/// Each in its color, with a ring that glides to the chosen one.
pub(super) fn accents(u: &Ui, key: &str, of: &Swatches) -> El {
    let (p, label) = (u.p, &*of.label);
    if u.awaits(of.reading) {
        return setting_row(p, key, label, &of.hint, &Progress::default(), skeleton(p, "reading", 254.0, DOT));
    }
    let Some(pick) = &of.pick else { return value_row(u, key, label, "", (&of.none, false), None) };
    let now = u.s.feed.picked(pick);
    let chosen = pick.options.iter().position(|color| color.value == now);
    // All of them take no more room than their dots and the ring.
    let dots = row().key("swatches").role("radiogroup").label(label).focus_group().motion(motion::SNAPPY);
    let dots = dots.my(-AROUND).ml(-AROUND).mr(INSET - AROUND);
    let dots = dots.children(chosen.map(|at| ring(u, at)));
    let dots = dots.children(pick.options.iter().map(|color| {
        let filled = of.colors.get(&color.value).map_or("", String::as_str);
        swatch(u, pick, color, filled, color.value == now)
    }));
    let progress = Progress::of(u, [&*of.setting]);
    let dots = u.needs_service(key, dots.description(progress.about(&of.hint)));
    setting_row(p, key, label, &of.hint, &progress, dots)
}

fn ring(u: &Ui, at: usize) -> El {
    el().key("ring")
        .size(RING, RING)
        .absolute(at as f32 * (DOT + GAP) + AROUND - INSET, AROUND - INSET)
        .radius(RING / 2.0)
        .border(2.0, u.p.accent)
        .lead(Spring::new(0.22, 0.0), Spring::new(0.28, 0.0))
        .a11y_hidden()
}

fn swatch(u: &Ui, pick: &Pick, of: &Offered, color: &str, on: bool) -> El {
    let p = u.p;
    let key = format!("accent-{}", of.value);
    let dot = el()
        .key("dot")
        // Clear of the ring around the chosen one.
        .ringed_at(INSET, p, &key)
        .size(DOT, DOT)
        .radius(DOT / 2.0)
        // One that atmosd names no color of shows none, rather than one of this window.
        .fill(hex(color).unwrap_or(p.t.control_track))
        .hover(p.t.hover)
        .a11y_hidden();
    let (pick, value) = (pick.clone(), of.value.clone());
    let button = el()
        .key(&*key)
        .role("radio")
        .label(&*of.label)
        .checked(on)
        .focusable(true)
        .focus_selected(on)
        .padding(AROUND)
        .press_scale(0.92)
        .child(dot)
        .on_press(move |s: &mut AppState| s.pick(&pick, &value));
    tipped(u, button, &key, &of.label, (Side::Top, TIP_DELAY))
}

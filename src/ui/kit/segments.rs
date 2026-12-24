//! Choices side by side.

use rune::tok::motion;
use rune::{Color, El, el, row, text};

use super::{CONTROL, Ringed, Ui, safe};
use crate::metrics::{Metric, Offered};
use crate::state::AppState;
use crate::theme::{Paint, radius, type_};

/// The room around the segments of a control and between them: the one under the pointer doesn't touch
/// the chosen one.
const SEGMENTS_PAD: f32 = 2.0;

/// How wide all of them are, with the room around them.
pub(super) fn segments(options: &[Offered]) -> f32 {
    options.len() as f32 * (segment(options) + SEGMENTS_PAD) + SEGMENTS_PAD
}

/// How wide each of them is.
fn segment(options: &[Offered]) -> f32 {
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    (longest as f32 * 7.0 + 22.0).max(52.0)
}

/// A few exclusive choices, with a thumb that slides to the chosen one.
pub fn segmented(
    p: Paint,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let (h, pad) = (CONTROL, SEGMENTS_PAD);
    let seg = segment(options);
    let chosen = options.iter().position(|o| o.value == now);

    let mut control = p
        .track(el())
        .key(format!("{key}-options"))
        .role("radiogroup")
        .label(label)
        .focus_group()
        .size(segments(options), h)
        .padding(pad)
        .radius(p.corner(radius::CONTROL))
        .motion(motion::SNAPPY);
    if let Some(i) = chosen {
        control = control.child(
            el().key("thumb")
                .size(seg, h - 2.0 * pad)
                .absolute(pad + i as f32 * (seg + pad), pad)
                .radius((p.corner(radius::CONTROL) - pad).max(0.0))
                .fill(p.raised)
                .border(p.hair, p.t.card_border)
                .shadow(1.0, 2.0, p.t.shadow)
                .lead(motion::LEAD, motion::DEFAULT)
                .a11y_hidden(),
        );
    }
    let each = options.iter().enumerate().map(|(i, option)| {
        let on = chosen == Some(i);
        let (choose, value) = (choose.clone(), option.value.clone());
        let own = format!("{key}-{}", safe(&option.value));
        el().key(own.clone())
            .role("radio")
            .label(option.label.clone())
            .checked(on)
            .focusable(true)
            .focus_selected(on)
            .ringed(p, &own)
            .size(seg, h - 2.0 * pad)
            .center()
            .radius((p.corner(radius::CONTROL) - pad).max(0.0))
            // Its name lights up. Only the chosen one has a box, or it would look as if two were.
            .hover_group()
            .press(if on { Color::TRANSPARENT } else { p.t.press })
            .on_press(move |s: &mut AppState| choose(s, &value))
            .child(
                text(option.label.clone())
                    .key("name")
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .group_color(p.t.text)
                    .a11y_hidden(),
            )
    });
    control.child(row().key("segments").gap(pad).children(each))
}

/// Whether options are few and short enough to show side by side. What the machine offers comes and
/// goes, and the control must not change with it: a second microphone doesn't turn a menu into
/// buttons.
pub fn side_by_side(u: &Ui, metric: Metric, options: &[Offered]) -> bool {
    if metric.options().is_none() || u.narrow() {
        return false;
    }
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    (2..=4).contains(&options.len()) && longest * options.len() <= 36
}

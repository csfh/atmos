//! Choices side by side.

use atmos_protocol::view::{Offered, Pick};
use rune::tok::{motion, space};
use rune::{Color, El, el, row, text};

use super::{CONTROL, Ringed, Ui};
use crate::state::{AppState, safe};
use crate::theme::{Paint, radius, type_};

/// The room around the segments of a control and between them: the one under the pointer doesn't touch
/// the chosen one.
const SEGMENTS_PAD: f32 = 2.0;

/// How wide each of them is, of this much in all. They are equal, unless the longest name would touch the
/// ends of its own: then each has the same room beside its name.
fn shares(options: &[Offered], width: f32) -> Vec<f32> {
    let names: Vec<f32> = options.iter().map(|o| rune::text::advance(&o.label, type_::LABEL).ceil()).collect();
    let count = names.len().max(1) as f32;
    let room = width - SEGMENTS_PAD * (count + 1.0);
    let longest = names.iter().copied().fold(0.0, f32::max);
    if room / count >= longest + 2.0 * space::S2 {
        return vec![room / count; names.len()];
    }
    let beside = (room - names.iter().sum::<f32>()) / count;
    // On whole pixels, and together as wide as all.
    let mut end = 0.0_f32;
    let share = |name: f32| {
        let start = end.round();
        end += name + beside;
        end.round() - start
    };
    names.into_iter().map(share).collect()
}

/// A few exclusive choices that share this width, with a thumb that slides to the chosen one.
pub fn segmented(
    p: Paint,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    width: f32,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let (h, pad) = (CONTROL, SEGMENTS_PAD);
    let shares = shares(options, width);
    let chosen = options.iter().position(|o| o.value == now);

    let mut control = p
        .track(el())
        .key(format!("{key}-options"))
        .role("radiogroup")
        .label(label)
        .focus_group()
        .size(width, h)
        .padding(pad)
        .radius(p.corner(radius::CONTROL))
        .motion(motion::SNAPPY);
    if let Some(i) = chosen {
        control = control.child(
            el().key("thumb")
                .size(shares[i], h - 2.0 * pad)
                .absolute(pad + shares[..i].iter().map(|share| share + pad).sum::<f32>(), pad)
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
            .size(shares[i], h - 2.0 * pad)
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

/// Whether the options of a pick are few and short enough to show side by side. What the machine offers comes and
/// goes, and the control must not change with it: a second microphone doesn't turn a menu into
/// buttons.
pub fn side_by_side(u: &Ui, pick: &Pick) -> bool {
    if !pick.fixed || u.narrow() {
        return false;
    }
    let options = &pick.options;
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    (2..=4).contains(&options.len()) && longest * options.len() <= 35
}

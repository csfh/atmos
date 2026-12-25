//! Sliders.

use std::rc::Rc;

use rune::tok::motion;
use rune::{Drag, El, Key, KeyEvent, Mods, Phase, Tx, el};

use super::{CLEAR, Ringed};
use crate::scale::Scale;
use crate::state::{AppState, Lever};
use crate::theme::Paint;

const KNOB: f32 = 16.0;

/// How near the pointer comes to what is usual for the knob to go there: hitting it exactly is hard.
const CATCH: f64 = 4.0;

/// As far as Page Up and Page Down go, which not every keyboard has. Shift and an arrow go as far.
const LEAP: f64 = 10.0;

/// How many steps a key takes the value of a slider while it is typed.
pub fn slider_steps(ev: &KeyEvent) -> Option<f64> {
    if (Mods { shift: false, ..ev.mods }) != Mods::default() {
        return None;
    }
    let far = if ev.mods.shift { LEAP } else { 1.0 };
    match ev.key {
        Key::Up => Some(far),
        Key::Down => Some(-far),
        Key::PageUp => Some(LEAP),
        Key::PageDown => Some(-LEAP),
        _ => None,
    }
}

/// Sets a level. Dragging shows where it would go and sets it once, on release: a change can
/// take the machine a moment. `held` says that it is being dragged, and `rests` that it has no effect
/// for now.
pub fn slider(p: Paint, w: f32, lever: Lever, label: &str, value: f64, said: &str, (held, rests): (bool, bool)) -> El {
    let scale = Rc::new(Scale::of(lever.metric));
    let travel = f64::from(w - KNOB);
    let half = f64::from(KNOB) / 2.0;
    let on_knob = move |x: f64, ratio: f64| (x - half - ratio * travel).abs() <= half + 2.0;
    let (by_step, by_limit, asked) = (lever.clone(), lever.clone(), lever.clone());

    let about = label.to_string();
    let (keys, ends) = (scale.clone(), scale.clone());
    let step = move |s: &mut AppState, steps: f64, tx: &mut Tx| {
        // The knob is where the key took it, also while the key is held.
        tx.instant();
        let now = s.moved(&by_step).or(s.level(&by_step)).unwrap_or(value);
        let next = keys.stepped(now, steps);
        if next != now {
            s.nudge(&by_step, next);
        }
    };
    let leap = step.clone();
    slider_look(p, w, &lever, label, value, said, (held, rests))
        .focusable(true)
        .on_step(move |s: &mut AppState, steps, tx| step(s, f64::from(steps), tx))
        .on_step_limit(move |s: &mut AppState, most, tx| {
            tx.instant();
            let now = s.moved(&by_limit).or(s.level(&by_limit)).unwrap_or(value);
            let end = ends.moved(now, if most { ends.max } else { ends.min });
            if end != now {
                s.nudge(&by_limit, end);
            }
        })
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if ev.mods == (Mods { shift: true, ..Mods::default() }) {
                let way = match ev.key {
                    Key::Right | Key::Up => LEAP,
                    Key::Left | Key::Down => -LEAP,
                    _ => return false,
                };
                leap(s, way, tx);
                return true;
            }
            let types = ev.key == Key::Enter && ev.mods == Mods::default();
            if types {
                s.ask_value(&asked, &about);
            }
            types
        })
        .hover_group()
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| {
            s.settle_nudge();
            // Where the knob was before the drag: `value` follows the pointer by now.
            let had = s.level(&lever).unwrap_or(value);
            let ratio = scale.place(had);
            let at = |x: f64| scale.caught((x - half) / travel, CATCH / travel);
            match d.phase {
                Phase::Down => {
                    let start = if on_knob(f64::from(d.x), ratio) { had } else { at(f64::from(d.x)) };
                    s.drag = Some((lever.clone(), start));
                }
                Phase::Move => {
                    let start = f64::from(d.start_x);
                    let grab = if on_knob(start, ratio) { start - half - ratio * travel } else { 0.0 };
                    s.drag = Some((lever.clone(), scale.moved(had, at(f64::from(d.x) - grab))));
                    tx.instant();
                }
                Phase::Up => {
                    let dropped = s.drag.take().filter(|_| !d.cancelled());
                    if let Some((_, v)) = dropped.filter(|(_, v)| *v != had) {
                        s.set_level(&lever, v);
                    }
                }
            }
        })
}

/// A slider that can't be moved, as what it sets has no effect for now.
pub fn still_slider(p: Paint, w: f32, lever: &Lever, label: &str, value: f64, said: &str) -> El {
    slider_look(p.unringed(), w, lever, label, value, said, (false, true)).disabled(true)
}

/// How a slider looks. `held` is while the pointer has it.
fn slider_look(
    p: Paint,
    w: f32,
    lever: &Lever,
    label: &str,
    value: f64,
    said: &str,
    (held, rests): (bool, bool),
) -> El {
    let scale = Scale::of(lever.metric);
    let (min, max) = (scale.min, scale.max);
    let (h, knob, bar) = (24.0, KNOB, 4.0);
    let travel = f64::from(w - knob);
    let half = f64::from(knob) / 2.0;
    let ratio = scale.place(value);
    // Where the fill starts: at zero, for what goes to both sides of it.
    let middle = (min < 0.0 && max > 0.0).then(|| scale.place(0.0));
    let (from, to) = match middle {
        Some(middle) => (half + ratio.min(middle) * travel, half + ratio.max(middle) * travel),
        // At its lowest nothing is filled, or that would look out from under the edge of the knob.
        None if ratio <= 0.0 => (0.0, 0.0),
        None => (0.0, half + ratio * travel),
    };
    let usual = scale.usual.map(|usual| scale.place(usual));
    let color = if rests && !held { p.at_rest() } else { p.accent };
    // On an accent as pale as the knob, that would be lost at the end of the fill. It is the one of a switch then.
    let face = p.knob_on;
    // Its edge is in the color of the fill, and as wide as it takes to tell the knob from the card.
    let line = if p.strong() || face != p.t.knob { 2.0 } else { p.hair };
    let key = lever.key();
    el().key(key.clone())
        .role("slider")
        .label(label)
        .range_value(value, min, max)
        .range_step(scale.step)
        .a11y_value(said)
        .size(w, h)
        .radius(h / 2.0)
        .motion(motion::SNAPPY)
        .child(
            el().key("track")
                .size(w, bar)
                .absolute(0.0, (h - bar) / 2.0)
                .radius(bar / 2.0)
                .fill(p.groove)
                .a11y_hidden(),
        )
        .child(
            el().key("fill")
                .size((to - from) as f32, bar)
                .absolute(from as f32, (h - bar) / 2.0)
                .radius(if middle.is_some() { 0.0 } else { bar / 2.0 })
                .fill(color)
                .a11y_hidden(),
        )
        .children(usual.map(|usual| {
            el().key("usual")
                .size(2.0, bar + 6.0)
                .absolute((half + usual * travel) as f32 - 1.0, (h - bar) / 2.0 - 3.0)
                .radius(1.0)
                .fill(p.t.text_secondary)
                .a11y_hidden()
        }))
        .child(
            // Says that the knob can be taken, and that it is.
            el().key("halo")
                .size(knob + 8.0, knob + 8.0)
                .absolute((ratio * travel) as f32 - 4.0, (h - knob) / 2.0 - 4.0)
                .radius(knob / 2.0 + 4.0)
                .fill(color.alpha(0.25))
                .group_opacity(if held { 1.0 } else { 0.0 }, 1.0)
                .a11y_hidden(),
        )
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute((ratio * travel) as f32, (h - knob) / 2.0)
                .radius(knob / 2.0)
                .fill(face)
                .border(line, color)
                .shadow(1.0, 3.0, p.t.knob_shadow)
                // As far from it as that of a switch, or it would melt into the edge.
                .ringed_at(CLEAR, p, &key)
                .a11y_hidden(),
        )
}

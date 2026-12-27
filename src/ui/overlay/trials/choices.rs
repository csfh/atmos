//! The two answers to whether a change is to be kept.

use atmos_protocol::view::Trial;
use rune::tok::space;
use rune::{El, Transition, text};

use crate::state::AppState;
use crate::theme::type_;
use crate::ui::kit::{Pressed, Ui, Weight, button};

pub(super) fn choices(u: &Ui, trial: &Trial, first: bool) -> [El; 2] {
    [choice(u, trial, false, first), choice(u, trial, true, first)]
}

/// The button that has it kept, or undone. The keys are for the `first` bar.
fn choice(u: &Ui, trial: &Trial, keep: bool, first: bool) -> El {
    let p = u.p;
    // Both have room for the keys: with them "Keep" would come to where "Undo" just was.
    let (key, label, weight, keys, ink, room) = match keep {
        true => ("trial-keep", "Keep", Weight::Strong, "Ctrl Enter", p.on_accent, 120.0),
        false => ("trial-undo", "Undo", Weight::Plain, "Ctrl Z", p.text_raised, 128.0),
    };
    let cap = (first && !u.narrow())
        .then(|| text(keys).key("keys").transition(Transition::none()).font(type_::CAPTION).color(ink).a11y_hidden());
    // The bar is there until atmosd says that the change is settled.
    let open = u.s.feed.can_turn(trial);
    let button = button(p, key, label, weight, open).gap(space::S2).children(cap);
    let button = if u.narrow() { button } else { button.w(room) };
    let button = if first { button.shortcut_hint(keys.replace(' ', "+")) } else { button };
    let own = trial.clone();
    // It keeps the focus while it waits.
    let button = button.label(format!("{label}: {}", trial.name)).focusable(true);
    button.pressed(move |s: &mut AppState| s.answer(&own, keep))
}

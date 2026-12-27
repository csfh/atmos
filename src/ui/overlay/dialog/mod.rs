//! The dialog over the page. What it asks, and what there is to say of what is typed, comes from atmosd.

mod buttons;
mod field;
mod problem;

use rune::tok::space;
use rune::{Color, El, Key, KeyEvent, ScrollSpec, Tx, Vec2, col, el, text};

use crate::state::{AppState, Dialog, Step, slider_key};
use crate::theme::type_;
use crate::ui::kit::{Ui, bare, floating, pops, prose, scrim, with_scroll_bar};
use buttons::buttons;
use field::asked;
use problem::problem;

pub use buttons::CANCEL;

/// The least space between a dialog and the edge of the window, that around all that it holds, and that around its body.
const EDGE: f32 = 16.0;
const PAD: f32 = 20.0;
const AROUND: f32 = 4.0;

pub fn dialog(u: &Ui, dialog: &Dialog) {
    let (s, p, asks) = (u.s, u.p, &dialog.asks);
    let body = col()
        .w_full()
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(12.0)
        .scroll_margin(space::S3)
        .child(held(u, dialog));
    let panel = col()
        .key("dialog")
        // One that only asks whether to go on interrupts, and is announced as such.
        .role(if asks.fields.is_empty() { "alertdialog" } else { "dialog" })
        .label(asks.title.clone())
        // What it is about to do is read as it opens, not only by who looks for it.
        .description(bare(&asks.body))
        .w_full()
        .max_w(400.0)
        .max_h(u.cx.layout_with("atmos-window", |[_, _, _, h]| h - 2.0 * EDGE).unwrap_or(f32::MAX))
        .padding(PAD - AROUND)
        .pr(0.0)
        .gap(space::S6 - AROUND)
        .fill(p.t.card)
        .modal(!s.wants_answer(dialog), AppState::dismiss)
        // The window doesn't hear the keys that are pressed in here, and this none of its fields.
        .on_key(tabbed)
        .child(with_scroll_bar(u, "body-area", "body", "held", body).shrink())
        .child(buttons(u, dialog));
    // Rune gives the keyboard back to what had it, which is gone if that was the menu that led here.
    let panel = match dialog.slide.as_deref().map(slider_key).or_else(|| s.form.asked_by.clone()) {
        Some(from) => panel.focus_return(from),
        None => panel,
    };
    // The panel is in the middle of it, so both grow from the same point.
    let place =
        el().key("dialog-layer").absolute(0.0, 0.0).w_full().h_full().padding(EDGE).center().child(floating(p, panel));
    let scrim = scrim("dialog-scrim", Color::BLACK.alpha(if p.dark { 0.5 } else { 0.3 }));
    u.layer.borrow_mut().extend([scrim, pops(place, Vec2::new(0.5, 0.5), 0.0)]);
}

/// All above the buttons. In a low window it scrolls, so that the buttons are always there. The space around it is
/// part of it, for the rings around its fields, and at the right for its scroll bar.
fn held(u: &Ui, dialog: &Dialog) -> El {
    let (p, asks) = (u.p, &dialog.asks);
    let title = text(asks.title.clone()).key("title").role("heading").level(2).font(type_::HEADING);
    let says = || prose(p, &asks.body).key("text").font(type_::BODY).color(p.t.text_secondary).wrap_anywhere();
    let about = col()
        .key("about")
        .w_full()
        .gap(6.0)
        .child(title.color(p.t.text).wrap_anywhere())
        .children((!asks.body.is_empty()).then(says));
    let refused = match &dialog.step {
        Step::Refused(why, None) => Some(problem(p, why).live_region(rune::LiveRegion::Assertive)),
        _ => None,
    };
    col()
        .key("held")
        .w_full()
        .padding(AROUND)
        .pr(PAD)
        .gap(16.0)
        .child(about)
        .children(asks.fields.iter().map(|field| asked(u, dialog, field)))
        .children(refused)
}

/// Tab in a dialog is about to come to a field, whose text is then typed over.
fn tabbed(s: &mut AppState, ev: &KeyEvent, _: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        s.select_fields();
        // From here on Rune shows where the focus is.
        s.arrival.ringed = None;
    }
    false
}

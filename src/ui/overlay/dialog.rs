//! The dialog over the page.

use rune::tok::space;
use rune::{Color, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, Vec2, col, el, row, text};

use crate::phrases::{bare, capital, mid_sentence, missing, sentence};
use crate::state::{AppState, Dialog, Field, Step};
use crate::theme::{Paint, type_};
use crate::ui::icons;
use crate::ui::kit::{
    Editing, Pressed, Ui, Weight, boxed, button, edged, field, floating, grown, icon_button, long_field, pops, prose,
    scrim, slider_steps, with_scroll_bar, working,
};

/// The key of the button that closes a dialog and does nothing. One without fields opens with the focus on it.
pub const CANCEL: &str = "dialog-cancel";

/// The least space between a dialog and the edge of the window, that around all that it holds, and that around its body.
const EDGE: f32 = 16.0;
const PAD: f32 = 20.0;
const AROUND: f32 = 4.0;

pub fn dialog(u: &Ui, dialog: &Dialog) {
    let (s, p) = (u.s, u.p);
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
        .role(if dialog.fields.is_empty() { "alertdialog" } else { "dialog" })
        .label(dialog.title.clone())
        // What it is about to do is read as it opens, not only by who looks for it.
        .description(bare(&dialog.body))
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
    let panel = match dialog.target.lever().map(|lever| lever.key()).or_else(|| s.form.asked_by.clone()) {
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
    let p = u.p;
    let title = text(dialog.title.clone()).key("title").role("heading").level(2).font(type_::HEADING);
    let says = prose(p, &dialog.body).key("text").font(type_::BODY).color(p.t.text_secondary).wrap_anywhere();
    let about = col()
        .key("about")
        .w_full()
        .gap(6.0)
        .child(title.color(p.t.text).wrap_anywhere())
        .children((!dialog.body.is_empty()).then_some(says));
    let refused = match &dialog.step {
        Step::Refused(reason, None) => Some(problem(p, reason).live_region(rune::LiveRegion::Assertive)),
        _ => None,
    };
    col()
        .key("held")
        .w_full()
        .padding(AROUND)
        .pr(PAD)
        .gap(16.0)
        .child(about)
        .children(dialog.fields.iter().map(|f| asked(u, dialog, f)))
        .children(refused)
}

/// A field with its name, and with what is wrong with it.
fn asked(u: &Ui, dialog: &Dialog, f: &Field) -> El {
    let (s, p, key) = (u.s, u.p, f.key());
    let edit = s.form.fields.get(&key);
    let label = match f.label {
        // The value itself, and not what is done with it.
        "" => dialog.title.strip_prefix("Change ").map_or_else(|| dialog.title.clone(), capital),
        label if f.optional => format!("{label} (optional)"),
        label => label.to_string(),
    };
    let wants = missing(match f.label {
        // Of what is typed for a slider the title says what it is of, and that isn't what is typed.
        "" if dialog.title.starts_with("Change ") && dialog.target.lever().is_none() => &label,
        "" => "Value",
        label => label,
    });
    let lacks = dialog.step == Step::Missing && s.lacks(f);
    // What is wrong stands at the field that it is about.
    let refused = match &dialog.step {
        Step::Refused(reason, Some(about)) if *about == f.name => Some(reason),
        _ => None,
    };
    let sent = matches!(dialog.step, Step::Sent(_));
    let (own, long) = (key.clone(), f.long);
    let changed = move |s: &mut AppState, _: &mut Tx| {
        if long {
            s.one_line(&own);
        }
        s.reconsider();
    };
    let editing = Editing::of(&key, changed).fixed(sent);
    // Said to be one: an address in gray could be taken for what is there already.
    let example = if f.example.is_empty() { String::new() } else { format!("For example, {}", f.example) };
    let input = match f.long {
        true => long_field(p, s, &key, &label).placeholder(example, p.t.text_secondary),
        false => field(p, s, &key, &label, &example),
    };
    let input = input.on_submit(|s: &mut AppState, _: &mut Tx| s.accept());
    let mut input = editing.input(s, input, |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
        slider_steps(ev).is_some_and(|steps| s.step_value(steps)) || tabbed(s, ev, tx)
    });
    if sent {
        input = input.read_only(true).caret(Color::TRANSPARENT, p.accent.alpha(0.3));
    }
    let bad = lacks || refused.is_some();
    if bad {
        input = input.invalid(true).description(refused.cloned().unwrap_or(wants.clone()));
    }
    let filled = if f.long { grown(u, &key, input) } else { boxed(p, s, &key, input) };
    let filled = filled.gap(space::S1).children(f.secret.then(|| reveal(p, s, f)));
    let filled = editing.menu(u, edit, filled);
    // Its field is a target as large as both.
    let to = key.clone();
    let written = text(label).key("label").font(type_::LABEL).color(p.t.text_secondary).a11y_hidden();
    let written = written.on_press(move |s: &mut AppState| s.enter_field(&to));
    // Something else has the name or the keys.
    let taken_by = match f.name {
        "name" => s.form.replaces.clone(),
        "keys" => s.taken_keys(dialog),
        _ => None,
    };
    col()
        .key(format!("{key}-field"))
        .w_full()
        .gap(space::S1)
        .children((!f.label.is_empty()).then_some(written))
        .child(if bad { wrong(p, filled, edit.is_some_and(|edit| edit.focused)) } else { filled })
        .children(lacks.then(|| problem(p, &wants)))
        .children(refused.map(|reason| problem(p, reason).live_region(rune::LiveRegion::Assertive)))
        .children(taken_by.map(|what| taken(p, &what)))
}

fn buttons(u: &Ui, dialog: &Dialog) -> El {
    let (s, p) = (u.s, u.p);
    let weight = if dialog.danger { Weight::Danger } else { Weight::Strong };
    let busy = matches!(dialog.step, Step::Sent(_));
    let accept = if s.form.replaces.is_some() { "Replace" } else { &dialog.button };
    // At the other side, as it takes nothing of what was typed.
    let reset = dialog.target.lever().and_then(|lever| {
        let usual = lever.scale().usual.filter(|usual| s.level(&lever) != Some(*usual))?;
        let does = format!("Reset to default ({})", lever.write(usual));
        let reset = button(p, "dialog-reset", "Reset to default", Weight::Quiet, !busy).label(does);
        // Its words begin where those above it do.
        Some(reset.ml(-space::S2).pressed(AppState::accept_usual))
    });
    row()
        .key("buttons")
        .w_full()
        .pl(AROUND)
        .pr(PAD)
        .pb(AROUND)
        .gap(space::S2)
        .justify_end()
        .center_y()
        .children(reset)
        .child(el().key("between").grow(1.0))
        .children(busy.then(|| working(p, "Working…", type_::HINT)))
        .child(button(p, CANCEL, "Cancel", Weight::Plain, true).pressed(AppState::dismiss))
        .child(button(p, "dialog-accept", accept, weight, !busy).pressed(AppState::accept))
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

/// The button in a field for a password that shows what was typed, or hides it again. Whoever types
/// there goes on typing.
fn reveal(p: Paint, s: &AppState, field: &Field) -> El {
    let key = field.key();
    let shown = s.form.fields.get(&key).is_some_and(TextEdit::is_revealed);
    let (does, glyph) = if shown { ("Hide", &icons::EYE_OFF) } else { ("Show", &icons::EYE) };
    let label = format!("{does} {}", mid_sentence(field.label));
    icon_button(p, &format!("{key}-reveal"), glyph, &label, 20.0)
        .mr(-space::S1)
        .keeps_text_selection()
        .pressed(move |s: &mut AppState| s.field(&key).set_revealed(!shown))
}

/// Says that the name typed is taken, and what would be lost.
pub(super) fn taken(p: Paint, what: &str) -> El {
    text(what)
        .key("taken")
        .font(type_::HINT)
        .color(p.t.text_secondary)
        .wrap_anywhere()
        .max_lines(3)
        .live_region(rune::LiveRegion::Polite)
}

/// What is wrong with what was typed.
fn problem(p: Paint, what: &str) -> El {
    prose(p, &sentence(what)).key("problem").font(type_::HINT).color(p.danger).wrap_anywhere()
}

/// The box of a field with something wrong. Only the one that is typed in has the ring, as elsewhere,
/// or several of them would all look typed in.
fn wrong(p: Paint, field: El, focused: bool) -> El {
    edged(p, field, p.danger, p.danger_fill, focused)
}

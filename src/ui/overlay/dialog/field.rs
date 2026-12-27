//! A field of a dialog with its name, and with what there is to say of what is typed in it.

use atmos_protocol::view::Field;
use rune::tok::space;
use rune::{Color, El, KeyEvent, LiveRegion, TextEdit, Tx, col, text};

use super::problem::{problem, wrong};
use super::tabbed;
use crate::state::{AppState, Dialog, Step, field_key};
use crate::theme::{Paint, type_};
use crate::ui::icons;
use crate::ui::kit::{Editing, Pressed, Ui, boxed, field, grown, icon_button, long_field, slider_steps};

pub(super) fn asked(u: &Ui, dialog: &Dialog, of: &Field) -> El {
    let (s, p, key) = (u.s, u.p, field_key(&of.name));
    let edit = s.form.fields.get(&key);
    let note = s.checked().and_then(|said| said.fields.get(&of.name));
    // That something is missing is only said once it was accepted without.
    let bad = note.filter(|note| note.error && note.lacks && dialog.step == Step::Missing);
    // What was wrong as it was accepted stands at the field that it is about.
    let refused = match &dialog.step {
        Step::Refused(why, Some(about)) if *about == of.name => Some(why.as_str()),
        _ => None,
    };
    let trouble = refused.or(bad.map(|note| note.text.as_str()));
    let filled = filled(u, dialog, of, trouble);
    // Its name is a target as large as its box.
    let to = key.clone();
    let name = || text(name(dialog, of)).key("label").font(type_::LABEL).color(p.t.text_secondary).a11y_hidden();
    let name = (!of.label.is_empty()).then(|| name().on_press(move |s: &mut AppState| s.enter_field(&to)));
    let trouble = trouble.map(|why| match refused {
        Some(_) => problem(p, why).live_region(LiveRegion::Assertive),
        None => problem(p, why),
    });
    col()
        .key(format!("{key}-field"))
        .w_full()
        .gap(space::S1)
        .children(name)
        .child(if trouble.is_some() { wrong(p, filled, edit.is_some_and(|edit| edit.focused)) } else { filled })
        .children(trouble)
        .children(note.filter(|note| !note.error).map(|note| news(p, &note.text)))
}

/// What a field is called. One without a name is all that its dialog asks for.
fn name(dialog: &Dialog, of: &Field) -> String {
    match &*of.label {
        "" => dialog.asks.title.clone(),
        label if of.optional => format!("{label} (optional)"),
        label => label.into(),
    }
}

/// The field in its box. `trouble` is what is wrong with it.
fn filled(u: &Ui, dialog: &Dialog, of: &Field, trouble: Option<&str>) -> El {
    let (s, p, key, label) = (u.s, u.p, field_key(&of.name), name(dialog, of));
    let sent = dialog.is_sent();
    let (own, long) = (key.clone(), of.long);
    let changed = move |s: &mut AppState, _: &mut Tx| {
        if long {
            s.one_line(&own);
        }
        s.reconsider();
    };
    let editing = Editing::of(&key, changed).fixed(sent);
    // Said to be one: an address in gray could be taken for what is there already.
    let example = if of.example.is_empty() { String::new() } else { format!("For example, {}", of.example) };
    let input = match of.long {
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
    if let Some(why) = trouble {
        input = input.invalid(true).description(why.to_string());
    }
    let filled = if of.long { grown(u, &key, input) } else { boxed(p, s, &key, input) };
    let filled = filled.gap(space::S1).children(s.is_hidden(of).then(|| reveal(p, s, &key, &of.label)));
    editing.menu(u, s.form.fields.get(&key), filled)
}

/// The button in a field for a password that shows what was typed, or hides it again. Whoever types
/// there goes on typing.
fn reveal(p: Paint, s: &AppState, key: &str, label: &str) -> El {
    let shown = s.form.fields.get(key).is_some_and(TextEdit::is_revealed);
    let (does, glyph) = if shown { ("Hide", &icons::EYE_OFF) } else { ("Show", &icons::EYE) };
    let own = key.to_string();
    icon_button(p, &format!("{key}-reveal"), glyph, &format!("{does}: {label}"), 20.0)
        .mr(-space::S1)
        .keeps_text_selection()
        .pressed(move |s: &mut AppState| s.field(&own).set_revealed(!shown))
}

/// What there is to know of what is typed, as that the name is taken and what would be lost.
fn news(p: Paint, what: &str) -> El {
    text(what)
        .key("taken")
        .font(type_::HINT)
        .color(p.t.text_secondary)
        .wrap_anywhere()
        .max_lines(3)
        .live_region(LiveRegion::Polite)
}

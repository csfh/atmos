//! Text fields.

use rune::tok::{TextStyle, space};
use rune::{Color, El, TextEdit, auto_grow, icon, row, text, text_input};

use super::buttons::icon_button;
use super::pressing::Pressed;
use super::surfaces::with_scroll_bar;
use super::{CONTROL, RING, Ui};
use crate::state::{AppState, safe};
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;

/// The text field with this key, bare. [`boxed`] puts it in its box.
pub fn field(p: Paint, s: &AppState, key: &str, label: &str, placeholder: &str) -> El {
    let field = input(p, s, key, label, type_::BODY.lh(LINE)).single_line().grow(1.0).min_w(0.0);
    field.placeholder(placeholder, p.t.text_secondary)
}

/// One for what can be long and is read letter by letter, such as a search path: it wraps, so that all of it can
/// be seen. [`grown`] puts it in its box.
pub fn long_field(p: Paint, s: &AppState, key: &str, label: &str) -> El {
    input(p, s, key, label, type_::CODE.lh(LINE)).w_full().wrap_anywhere()
}

const LINE: f32 = 20.0;

fn input(p: Paint, s: &AppState, key: &str, label: &str, font: TextStyle) -> El {
    let (blank, own) = (TextEdit::new(""), key.to_string());
    text_input(s.form.fields.get(key).unwrap_or(&blank), font)
        .key(safe(key))
        .label(label)
        .color(p.t.text)
        .caret(p.accent, p.accent.alpha(0.3))
        .on_edit(rune::edit_access(move |s: &mut AppState| s.field(&own)))
}

pub fn boxed(p: Paint, s: &AppState, key: &str, field: El) -> El {
    let focused = s.form.fields.get(key).is_some_and(|edit| edit.focused);
    field_box(p, &format!("{}-box", safe(key)), focused).child(field)
}

/// The box of a [`long_field`]. It grows with what is typed, and scrolls from the seventh line on. Then a line
/// fades at the edge that more of it lies behind, and the scroll bar has the space beside the text.
pub fn grown(u: &Ui, key: &str, field: El) -> El {
    const LINES: usize = 6;
    const FADE: f32 = 12.0;
    let own = safe(key);
    let focused = u.s.form.fields.get(key).is_some_and(|edit| edit.focused);
    let field = auto_grow(field, 1, LINES).pr(space::S2).scroll_edge_fade(FADE).scroll_margin(FADE);
    let field = with_scroll_bar(u, &format!("{own}-area"), "scroll", &own, field).grow(1.0).min_w(0.0);
    let frame = frame(u.p, &format!("{own}-box"), focused).pr(0.0);
    frame.min_h(CONTROL).py((CONTROL - LINE) / 2.0).child(field)
}

/// The edge of a text field and the ring around it, in these colors while it is typed in.
pub fn edged(p: Paint, field: El, edge: Color, ring: Color, focused: bool) -> El {
    // Whole while typed in: a hairline of a sharp screen would be lost beside the ring.
    let width = if focused { p.hair.max(1.0) } else { p.hair };
    field.border(width, edge).outline(RING, 0.0, ring.alpha(if focused { p.halo } else { 0.0 }))
}

/// The box of every text field. It shows the ring whenever it is typed in, however it got there.
pub fn field_box(p: Paint, key: &str, focused: bool) -> El {
    frame(p, key, focused).h(CONTROL)
}

fn frame(p: Paint, key: &str, focused: bool) -> El {
    let field = row().key(key).w_full().px(space::S2).center_y().radius(p.corner(radius::CONTROL)).fill(p.field);
    edged(p, field, if focused { p.accent } else { p.field_edge }, p.ring, focused)
}

/// The box of a field that searches: a glass, what is typed, and a cross that takes it back.
/// `note` stands before the cross.
pub fn find_box(
    p: Paint,
    key: &str,
    edit: Option<&TextEdit>,
    input: El,
    note: Option<String>,
    clear: impl Fn(&mut AppState) + 'static,
) -> El {
    glass(p, field_box(p, key, edit.is_some_and(|edit| edit.focused)), edit, input, note, clear)
}

/// The same in a `place` that isn't a box of its own, such as the top of a menu.
pub fn glass(
    p: Paint,
    place: El,
    edit: Option<&TextEdit>,
    input: El,
    note: Option<String>,
    clear: impl Fn(&mut AppState) + 'static,
) -> El {
    let typed = edit.is_some_and(|edit| !edit.text.is_empty());
    let cross = || {
        icon_button(p, "clear", &icons::CLOSE, "Clear search", 20.0).mr(-space::S1).pressed_tx(move |s, tx| {
            clear(s);
            tx.instant();
        })
    };
    let note = note.map(|note| text(note).key("count").font(type_::CAPTION).color(p.t.text_secondary));
    place
        .gap(6.0)
        .child(icon(&icons::SEARCH, 14.0).key("glass").color(p.t.text_secondary).a11y_hidden())
        .child(input)
        .children(note)
        .children(typed.then(cross))
}

/// Takes a space out of a search that has nothing else: it finds nothing, and would hide what the field
/// is for.
pub fn no_blank(edit: &mut TextEdit) {
    if !edit.text.is_empty() && edit.text.trim().is_empty() {
        edit.clear();
    }
}

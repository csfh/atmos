//! Text fields.

use rune::tok::space;
use rune::{Color, El, TextEdit, icon, row, text, text_input};

use super::buttons::{Pressed, icon_button};
use super::{CONTROL, RING, safe};
use crate::state::AppState;
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;

/// The text field with this key, bare. [`boxed`] puts it in its box.
pub fn field(p: Paint, s: &AppState, key: &str, label: &str, placeholder: &str) -> El {
    let (blank, own) = (TextEdit::new(""), key.to_string());
    text_input(s.fields.get(key).unwrap_or(&blank), type_::BODY.lh(20.0))
        .key(safe(key))
        .label(label)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.t.text)
        .placeholder(placeholder, p.t.text_secondary)
        .caret(p.accent, p.accent.alpha(0.3))
        .on_edit(rune::edit_access(move |s: &mut AppState| s.field(&own)))
}

pub fn boxed(p: Paint, s: &AppState, key: &str, field: El) -> El {
    let focused = s.fields.get(key).is_some_and(|edit| edit.focused);
    field_box(p, &format!("{}-box", safe(key)), focused).child(field)
}

/// The edge of a text field and the ring around it, in these colors while it is typed in.
pub fn edged(p: Paint, field: El, edge: Color, ring: Color, focused: bool) -> El {
    // Whole while typed in: a hairline of a sharp screen would be lost beside the ring.
    let width = if focused { p.hair.max(1.0) } else { p.hair };
    field.border(width, edge).outline(RING, 0.0, ring.alpha(if focused { p.halo } else { 0.0 }))
}

/// The box of every text field. It shows the ring whenever it is typed in, however it got there.
pub fn field_box(p: Paint, key: &str, focused: bool) -> El {
    let field =
        row().key(key).h(CONTROL).w_full().px(space::S2).center_y().radius(p.corner(radius::CONTROL)).fill(p.field);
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
    let typed = edit.is_some_and(|edit| !edit.text.is_empty());
    let cross = || {
        icon_button(p, "clear", &icons::CLOSE, "Clear search", 20.0).mr(-space::S1).pressed_tx(move |s, tx| {
            clear(s);
            tx.instant();
        })
    };
    let note = note.map(|note| text(note).key("count").font(type_::CAPTION).color(p.t.text_secondary));
    field_box(p, key, edit.is_some_and(|edit| edit.focused))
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

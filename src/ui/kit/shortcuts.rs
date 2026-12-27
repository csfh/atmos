//! Keys, drawn as caps.

use rune::tok::space;
use rune::{El, row, text};

use super::words::marked;
use crate::pages::{CAP, CAP_PAD, keys_of};
use crate::theme::{Paint, type_};

/// A key as it looks on a keyboard. `query` is what its list is searched for.
pub fn key_cap(p: Paint, key: &str, query: &str) -> El {
    row()
        .key("cap")
        .h(CAP)
        .min_w(CAP)
        .px(CAP_PAD)
        .center()
        .radius(p.corner(4.0))
        .fill(p.t.control_track)
        .border(p.hair, p.t.card_border)
        .child(marked(p, key, query, 1).key("name").font(type_::CAPTION).color(p.t.text_secondary))
}

/// A shortcut in a line of text, with its keys as people know them.
pub fn keys_said(shortcut: &str) -> String {
    keys_of(shortcut).join(" + ")
}

/// Shortcuts of which any one will do. `query` is what their list is searched for.
pub fn shortcuts(p: Paint, all: &[String], query: &str) -> El {
    let query = query.replace('+', " ");
    let mut line = row().key("keys").gap(space::S2).center_y().role("group").label(all.join(" or "));
    for (i, shortcut) in all.iter().enumerate() {
        if i > 0 {
            let or = text("or").key(format!("or-{i}")).font(type_::HINT).color(p.t.text_secondary);
            line = line.child(or.a11y_hidden());
        }
        let caps =
            keys_of(shortcut).into_iter().enumerate().map(|(j, key)| key_cap(p, &key, &query).key(format!("cap-{j}")));
        line = line.child(row().key(format!("shortcut-{i}")).gap(space::S1).center_y().children(caps).a11y_hidden());
    }
    line
}

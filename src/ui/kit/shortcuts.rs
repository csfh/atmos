//! Keys, drawn as caps.

use rune::tok::space;
use rune::{El, row, text};

use super::words::marked;
use crate::theme::{Paint, type_};

/// How high a key is, and how wide at least.
const CAP: f32 = 20.0;

/// The room beside the name of a key.
const CAP_PAD: f32 = 5.0;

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

/// The keys of a shortcut written like "Super + AudioMute", as people know them.
pub(super) fn keys_of(shortcut: &str) -> Vec<String> {
    let spaced = |key: &str| {
        let mut out = String::new();
        for c in key.chars() {
            if c.is_ascii_uppercase() && out.ends_with(|last: char| last.is_ascii_lowercase()) {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };
    shortcut.split(" + ").map(spaced).collect()
}

/// Whether these shortcuts leave their row enough room for its whole name, also in the narrowest window.
pub fn beside(name: &str, all: &[String]) -> bool {
    /// How wide what is in a row is there, but for the gap between the name and the keys.
    const ROOM: f32 = 396.0;
    let cap = |key: &String| (rune::text::advance(key, type_::CAPTION).ceil() + 2.0 * CAP_PAD).max(CAP) + space::S1;
    let caps: f32 = all.iter().flat_map(|shortcut| keys_of(shortcut)).map(|key| cap(&key)).sum();
    let or = rune::text::advance("or", type_::HINT).ceil() + 2.0 * space::S2;
    rune::text::advance(name, type_::STRONG).ceil() + caps + or * all.len().saturating_sub(1) as f32 <= ROOM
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

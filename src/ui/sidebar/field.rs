//! The search field of the sidebar.

use rune::tok::space;
use rune::{El, Key, KeyEvent, Tx, el, row, text_input};

use super::enter;
use crate::state::{AppState, result_key};
use crate::theme::type_;
use crate::ui::keys::step;
use crate::ui::kit::{self, PAGE_ROWS, Ui};
use crate::ui::{BAR, LANDING};

pub(super) fn search_field(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let editing = kit::Editing::new("search", |s| &mut s.search.field, typed);
    let mut input = text_input(&s.search.field, type_::BODY.lh(20.0))
        .key("search")
        .label("Search settings")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.t.text)
        .placeholder("Search", p.t.text_secondary)
        .caret(p.accent, p.accent.alpha(0.3))
        .on_edit(|s: &mut AppState| &mut s.search.field)
        .on_submit(submit);
    if let Some(on) = s.found().get(s.highlighted()) {
        input = input.active_descendant(result_key(on));
    }
    let input = editing.input(s, input, keys);
    // Hands the focus to what is opened, see `landing`.
    let handover = || el().key("handover").absolute(0.0, 0.0).a11y_hidden().focus_return(LANDING);
    let mut field = kit::find_box(p, "search-box", Some(&s.search.field), input, None, clear_search)
        .children(s.searching().then(handover));
    if !s.search.field.focused && s.search.query.is_empty() {
        field = field.child(kit::key_cap(p, "/", "").a11y_hidden());
    }
    let field = editing.menu(u, Some(&s.search.field), field);
    row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(field)
}

fn typed(s: &mut AppState, tx: &mut Tx) {
    kit::no_blank(&mut s.search.field);
    let had = std::mem::replace(&mut s.search.query, s.search.field.text.clone());
    // With a space after a word it finds the same.
    if had.trim() == s.search.query.trim() {
        return;
    }
    (s.search.row, s.search.entered) = (None, false);
    tx.scroll_to_y("nav-scroll", 0.0);
}

fn keys(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        _ if ev.mods.cmd || ev.mods.ctrl => false,
        Key::Down => step(s, 1, tx),
        Key::Up => step(s, -1, tx),
        Key::PageDown => step(s, PAGE_ROWS, tx),
        Key::PageUp => step(s, -PAGE_ROWS, tx),
        Key::Escape => {
            s.clear_search();
            tx.blur();
            tx.instant();
            true
        }
        _ => false,
    }
}

/// Return opens the highlighted result, or with nothing typed closes the search.
fn submit(s: &mut AppState, tx: &mut Tx) {
    if s.searching() {
        s.search.entered = true;
        enter(s, tx);
        return;
    }
    s.clear_search();
    tx.blur();
    tx.instant();
}

/// Empties the search, to type another.
pub(super) fn clear_search(s: &mut AppState) {
    s.clear_search();
    s.open_search();
}

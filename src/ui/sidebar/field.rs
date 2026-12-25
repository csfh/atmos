//! The search field of the sidebar.

use rune::tok::space;
use rune::{El, Key, KeyEvent, Tx, el, row, text_input};

use crate::state::{AppState, Landing};
use crate::theme::type_;
use crate::ui::BAR;
use crate::ui::focus::LANDING;
use crate::ui::keys::{PAGE, step, to_top};
use crate::ui::kit::{self, Ui};

pub(super) fn search_field(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let changed = |s: &mut AppState, tx: &mut Tx| {
        kit::no_blank(&mut s.search);
        let had = std::mem::replace(&mut s.search_query, s.search.text.clone());
        // With a space after a word it finds the same.
        if had.trim() == s.search_query.trim() {
            return;
        }
        s.found_row = None;
        tx.scroll_to_y("nav-scroll", 0.0);
    };
    let editing = kit::Editing::new("search", |s| &mut s.search, changed);
    let keys = |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| match ev.key {
        _ if ev.mods.cmd || ev.mods.ctrl => false,
        Key::Down => step(s, 1, tx),
        Key::Up => step(s, -1, tx),
        Key::PageDown => step(s, PAGE, tx),
        Key::PageUp => step(s, -PAGE, tx),
        Key::Escape => {
            s.clear_search();
            tx.blur();
            tx.instant();
            true
        }
        _ => false,
    };
    let mut input = text_input(&s.search, type_::BODY.lh(20.0))
        .key("search")
        .label("Search settings")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.t.text)
        .placeholder("Search", p.t.text_secondary)
        .caret(p.accent, p.accent.alpha(0.3))
        .on_edit(|s: &mut AppState| &mut s.search)
        .on_submit(|s: &mut AppState, tx| {
            let found = s.found();
            if s.searching() {
                // With nothing to open, what was typed stays to be put right.
                let Some(chosen) = found.get(s.highlighted(&found)) else { return };
                if chosen.is_all() {
                    // The focus goes to the search of that list.
                    s.go(chosen);
                    return tx.instant();
                }
                to_top(s, chosen.key.is_none().then_some(chosen.hub), tx);
                // This clears the search.
                s.go(chosen);
                s.arriving = true;
                s.landing = Some(Landing::on(chosen));
            } else {
                s.clear_search();
            }
            if s.landing.is_none() {
                tx.blur();
            }
            tx.instant();
        });
    let found = if s.searching() { s.found() } else { Vec::new() };
    let on = found.get(s.highlighted(&found));
    if let Some(on) = on {
        input = input.active_descendant(on.row());
    }
    let input = editing.input(s, input, keys);
    // Hands the focus to what is opened, see `landing`.
    let handover = || el().key("handover").absolute(0.0, 0.0).a11y_hidden().focus_return(LANDING);
    let mut field = kit::find_box(p, "search-box", Some(&s.search), input, None, clear_search)
        .children(s.searching().then(handover));
    if !s.search.focused && s.search_query.is_empty() {
        field = field.child(kit::key_cap(p, "/", "").a11y_hidden());
    }
    let field = editing.menu(u, Some(&s.search), field);
    row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(field)
}

/// Empties the search, to type another.
pub(super) fn clear_search(s: &mut AppState) {
    s.clear_search();
    s.open_search();
}

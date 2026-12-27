//! A menu whose options are all in sight, or nearly. Letters lead to those that begin with them.

use rune::{El, KeyEvent, Tx};

use super::MENU_MAX;
use super::option::{option_key, option_row};
use super::picker::{Menu, chooses, list};
use super::typing::{named_values, spell};
use crate::state::{AppState, safe};

pub(super) fn short_menu(of: &Menu, menu: El) -> El {
    let (u, p, options, now) = (of.u, of.u.p, &of.pick.options, of.now);
    // It opens with the highlight on what is chosen, or on what was typed. Rune would show that
    // only at the first arrow, which then wouldn't move it, so it is drawn here until something
    // else has it.
    let start = u.s.menu.pointed.as_deref();
    let names = named_values(options);
    let rows = options.iter().enumerate().map(|(i, option)| {
        let row = option_row(p, option, of.icon(option), option.value == now, (i, options.len()), None)
            .focusable(true)
            .focus_selected(option.value == start.unwrap_or(now))
            .on_press(chooses(of.pick, &option.value));
        if start == Some(option.value.as_str()) {
            return row.fill(p.selected);
        }
        row.focus_highlight(p.selected).on_hover(|s: &mut AppState| s.menu.pointed = None)
    });
    // The letters that opened it. When more follow, its options are built again: then the focus,
    // which can't be sent anywhere, goes to the one that they lead to.
    let typed = u.s.menu.word.as_ref().map_or("", |(typed, _)| typed);
    let held = if typed.is_empty() { "options".to_string() } else { safe(&format!("options {typed}")) };
    let listbox = of
        .listbox()
        .focus_return(option_key(start.unwrap_or(now)))
        .focus_group()
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| spell(s, ev, tx, &names))
        .child(list().key(held.clone()).children(rows));
    menu.min_w(u.control_width()).max_w(MENU_MAX).child(of.scrolling(&held, listbox))
}

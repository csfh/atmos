//! A menu with a search field, for when there are many options.

use std::rc::Rc;

use atmos_protocol::view::Offered;
use rune::tok::space;
use rune::{Color, El, GrowthSpec, Key, KeyEvent, Tx, col, el, row};

use super::option::{BESIDE_NAME, OPTION_ICON, Searched, high_as, option_icon, option_key, option_row};
use super::picker::{Menu, chooses, list};
use super::{MENU_MAX, pointable};
use crate::state::{AppState, MENU_FIND};
use crate::theme::type_;
use crate::ui::kit::editing::Editing;
use crate::ui::kit::fields::{field, glass, no_blank};
use crate::ui::kit::rows::note_row;
use crate::ui::kit::words::heard;
use crate::ui::kit::{PAGE_ROWS, Ui};

/// How high the search of a menu is.
pub(super) const FIND: f32 = 36.0;

/// Where the highlight is among what was found: on the first after the search has changed.
fn at(s: &AppState, found: &[Offered]) -> usize {
    found.iter().position(|o| Some(&o.value) == s.menu.pointed.as_ref()).unwrap_or(0)
}

/// Fills a menu that is searched. The keyboard stays in its field, where the arrows move a
/// highlight through the options, the pointer moves the same one, and Enter chooses it. Only the
/// options in view are built: there are hundreds of time zones.
pub(super) fn search_menu(of: &Menu, menu: El) -> El {
    let (u, p) = (of.u, of.u.p);
    let (found, says) = u.s.options(of.pick);
    let found: Rc<[Offered]> = found.into();
    let pointed = found.get(at(u.s, &found)).map(|o| o.value.clone());
    let what = format!("Search {}", of.pick.find);
    let find = find(u, what.trim_end(), &found, pointed.as_deref());
    // What scrolls goes under the line, and not under what is typed.
    let line = el().key("find-edge").w_full().h(p.hair).fill(p.t.separator).a11y_hidden();
    // Only heard, as the keyboard stays in the field: how many options are left.
    let find = col().key("find").w_full().child(find).child(line).child(heard(says.into()));
    let width = width(of, &what);
    let listbox = if found.is_empty() {
        let none = note_row(p, "none", says).px(space::S2).py(space::S2).a11y_hidden();
        of.listbox().child(list().child(none))
    } else {
        let (count, now, keys) = (found.len(), of.now.to_string(), found.clone());
        let (pick, high, icons) = (of.pick.clone(), high_as(&of.pick.options), of.has_icons());
        let query = u.s.typed(MENU_FIND).trim().to_lowercase();
        of.listbox().child(list().growth(GrowthSpec::default()).virtual_rows(
            count,
            high,
            move |_: &AppState, i| option_key(&keys[i].value).into(),
            move |s: &AppState, i| {
                let option = &found[i];
                let picture = icons.then(|| option_icon(p, s, &pick, option));
                let highlighted = pointed.as_ref() == Some(&option.value);
                let how = Searched { query: &query, known: s.known_as(option), high, wide: width };
                let row = option_row(p, option, picture, option.value == now, (i, count), Some(how))
                    .focus_selected(highlighted)
                    .fill(if highlighted { p.selected } else { Color::TRANSPARENT })
                    .on_press(chooses(&pick, &option.value));
                pointable(row, |s| &mut s.menu.pointed, option.value.clone())
            },
        ))
    };
    menu.w(width).child(find).child(of.scrolling("options", listbox.preserve_focus_on_press(true)))
}

/// Its field, which says `what` it searches. The keyboard is in it for as long as the menu is open, so it needs no box
/// and no ring to say so. Its glass stands above the names of the options, and its cross above their check marks.
fn find(u: &Ui, what: &str, found: &Rc<[Offered]>, pointed: Option<&str>) -> El {
    let editing = Editing::of(MENU_FIND, |s: &mut AppState, tx: &mut Tx| {
        no_blank(s.field(MENU_FIND));
        s.menu.pointed = None;
        s.search_pick();
        tx.scroll_to_y("listbox", 0.0);
    });
    let input = field(u.p, u.s, MENU_FIND, what, what);
    let input = if let Some(value) = pointed { input.active_descendant(option_key(value)) } else { input };
    let found = found.clone();
    let input = editing
        .input(u.s, input, move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let by = match ev.key {
                _ if ev.mods.cmd || ev.mods.ctrl => return false,
                Key::Down => 1,
                Key::Up => -1,
                Key::PageDown => PAGE_ROWS,
                Key::PageUp => -PAGE_ROWS,
                Key::Home if !ev.mods.shift => isize::MIN,
                Key::End if !ev.mods.shift => isize::MAX,
                _ => return false,
            };
            tx.instant();
            let last = found.len().saturating_sub(1);
            if let Some(option) = found.get(at(s, &found).saturating_add_signed(by).min(last)) {
                s.menu.pointed = Some(option.value.clone());
                tx.scroll_into_view_in("listbox", option_key(&option.value));
            }
            true
        })
        .on_submit(|s: &mut AppState, _: &mut Tx| s.enter_pick());
    let clear = |s: &mut AppState| {
        s.empty_field(MENU_FIND);
        s.menu.pointed = None;
        s.search_pick();
    };
    let edit = u.s.form.fields.get(MENU_FIND);
    let bar = row().key("menu-find-box").w_full().h(FIND).px(space::S3).center_y();
    editing.menu(u, edit, glass(u.p, bar, edit, input, None, clear))
}

/// As wide as the longest of all options needs, so that it doesn't change with those in view. Of hundreds
/// only those of nearly as many letters are measured.
fn width(of: &Menu, what: &str) -> f32 {
    /// What the search says would go on a second line, out of its field. It has a glass before it, and the edges
    /// of the field and the menu around it.
    const AROUND: f32 = 52.0;
    let options = &of.pick.options;
    let letters = |o: &Offered| o.label.chars().count();
    let most = options.iter().map(letters).max().unwrap_or(0);
    let long = options.iter().filter(|o| letters(o) * 10 >= most * 9);
    let longest = long.map(|o| rune::text::advance(&o.label, type_::LABEL).ceil()).fold(0.0, f32::max);
    let told = options.iter().filter(|o| !o.about.is_empty());
    let longest = told.map(|o| rune::text::advance(&o.about, type_::HINT).ceil()).fold(longest, f32::max);
    let searched = rune::text::advance(what, type_::BODY).ceil() + AROUND;
    let beside = BESIDE_NAME + if of.has_icons() { OPTION_ICON + space::S2 } else { 0.0 };
    (longest + beside + 4.0).max(searched).clamp(of.u.control_width(), MENU_MAX)
}

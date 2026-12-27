//! A menu with a search field, for when there are many options.

use std::rc::Rc;

use rune::tok::space;
use rune::{Color, El, GrowthSpec, Key, KeyEvent, Tx, col, el, row};

use super::option::{BESIDE_NAME, OPTION_ICON, has_icons, high_as, option_icon, option_key, option_row};
use super::{MENU_MAX, pointable, scrolling};
use crate::metrics::Offered;
use crate::phrases::no_match;
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::kit::Ui;
use crate::ui::kit::editing::Editing;
use crate::ui::kit::fields::{field, glass, no_blank};
use crate::ui::kit::rows::note_row;
use crate::ui::kit::words::heard;

/// With more options than this a menu can be searched.
pub(super) const SEARCHED: usize = 12;

/// How high the search of a menu is.
pub(super) const FIND: f32 = 36.0;
pub const MENU_FIND: &str = "menu-find";

/// What the search of a menu says, from the name of its setting: "Search time zones".
fn searches(label: &str) -> String {
    // In a list the name of its row follows.
    let one = label.split(':').next().unwrap_or(label);
    let mut letters = one.chars();
    let first = letters.next().map(|first| first.to_lowercase().to_string()).unwrap_or_default();
    let rest = letters.as_str();
    format!("Search {first}{rest}{}", if one.ends_with('s') { "" } else { "s" })
}

/// Fills a menu that is searched. The keyboard stays in its field, where the arrows move a
/// highlight through the options, the pointer moves the same one, and Enter chooses it. Only the
/// options in view are built: there are hundreds of time zones.
pub(super) fn search_menu(
    u: &Ui,
    (key, label, options): (&str, &str, &[Offered]),
    now: &str,
    menu: El,
    listbox: El,
    list: El,
    pick: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    /// How many options Page Up and Page Down pass.
    const PAGE: isize = 9;
    let p = u.p;
    let pictures = has_icons(key, options);
    let query = u.s.typed(MENU_FIND).trim().to_lowercase();
    let found: Rc<[Offered]> = crate::pages::options(options, &query).into_iter().cloned().collect();
    // The highlighted option, which is the first one after the search has changed.
    let at = |s: &AppState, found: &[Offered]| {
        found.iter().position(|o| Some(&o.value) == s.menu.pointed.as_ref()).unwrap_or(0)
    };
    let pointed = found.get(at(u.s, &found)).map(|o| o.value.clone());

    let what = searches(label);
    let (by_key, by_enter, choose) = (found.clone(), found.clone(), pick.clone());
    let editing = Editing::of(MENU_FIND, |s: &mut AppState, tx: &mut Tx| {
        no_blank(s.field(MENU_FIND));
        s.menu.pointed = None;
        tx.scroll_to_y("listbox", 0.0);
    });
    let input = field(p, u.s, MENU_FIND, &what, &what);
    let input = if let Some(value) = &pointed { input.active_descendant(option_key(value)) } else { input };
    let input = editing
        .input(u.s, input, move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let by = match ev.key {
                _ if ev.mods.cmd || ev.mods.ctrl => return false,
                Key::Down => 1,
                Key::Up => -1,
                Key::PageDown => PAGE,
                Key::PageUp => -PAGE,
                Key::Home if !ev.mods.shift => isize::MIN,
                Key::End if !ev.mods.shift => isize::MAX,
                _ => return false,
            };
            tx.instant();
            let last = by_key.len().saturating_sub(1);
            if let Some(option) = by_key.get(at(s, &by_key).saturating_add_signed(by).min(last)) {
                s.menu.pointed = Some(option.value.clone());
                tx.scroll_into_view_in("listbox", option_key(&option.value));
            }
            true
        })
        .on_submit(move |s: &mut AppState, _: &mut Tx| {
            if let Some(option) = by_enter.get(at(s, &by_enter)) {
                choose(s, &option.value);
            }
        });
    let clear = |s: &mut AppState| {
        s.empty_field(MENU_FIND);
        s.menu.pointed = None;
    };
    let edit = u.s.form.fields.get(MENU_FIND);
    // The keyboard is in it for as long as the menu is open, so it needs no box and no ring to say so. Its glass
    // stands above the names of the options, and its cross above their check marks.
    let bar = row().key("menu-find-box").w_full().h(FIND).px(space::S3).center_y();
    let find = editing.menu(u, edit, glass(p, bar, edit, input, None, clear));
    // Only heard, as the keyboard stays in the field: how many options are left.
    let said = match found.len() {
        _ if query.trim().is_empty() => String::new(),
        0 => no_match(u.s.typed(MENU_FIND)),
        1 => "1 option".into(),
        n => format!("{n} options"),
    };
    // What scrolls goes under the line, and not under what is typed.
    let line = el().key("find-edge").w_full().h(p.hair).fill(p.t.separator).a11y_hidden();
    let find = col().key("find").w_full().child(find).child(line).child(heard(said));

    // As wide as the longest of all options needs, so that it doesn't change with those in view. Of hundreds
    // only those of nearly as many letters are measured.
    let letters = |o: &Offered| o.label.chars().count();
    let most = options.iter().map(letters).max().unwrap_or(0);
    let long = options.iter().filter(|o| letters(o) * 10 >= most * 9);
    let longest = long.map(|o| rune::text::advance(&o.label, type_::LABEL).ceil()).fold(0.0, f32::max);
    let told = options.iter().filter(|o| !o.about.is_empty());
    let longest = told.map(|o| rune::text::advance(&o.about, type_::HINT).ceil()).fold(longest, f32::max);
    // What the search says would go on a second line, out of its field. It has a glass before it, and the edges
    // of the field and the menu around it.
    const AROUND: f32 = 52.0;
    let said = rune::text::advance(&what, type_::BODY).ceil() + AROUND;
    let beside = BESIDE_NAME + if pictures { OPTION_ICON + space::S2 } else { 0.0 };
    let width = (longest + beside + 4.0).max(said).clamp(u.control_width(), MENU_MAX);

    let listbox = if found.is_empty() {
        listbox.child(
            list.child(note_row(p, "none", &no_match(u.s.typed(MENU_FIND))).px(space::S2).py(space::S2).a11y_hidden()),
        )
    } else {
        let (count, now, keys) = (found.len(), now.to_string(), found.clone());
        let (of, high) = (key.to_string(), high_as(options));
        listbox.child(list.growth(GrowthSpec::default()).virtual_rows(
            count,
            high,
            move |_: &AppState, i| option_key(&keys[i].value).into(),
            move |s: &AppState, i| {
                let option = &found[i];
                let picture = pictures.then(|| option_icon(p, s, &of, option));
                let highlighted = pointed.as_ref() == Some(&option.value);
                let (pick, value, over) = (pick.clone(), option.value.clone(), option.value.clone());
                let row = option_row(p, option, picture, option.value == now, (i, count), Some((&query, high, width)))
                    .focus_selected(highlighted)
                    .fill(if highlighted { p.selected } else { Color::TRANSPARENT })
                    .on_press(move |s: &mut AppState| pick(s, &value));
                pointable(row, |s| &mut s.menu.pointed, over)
            },
        ))
    };
    menu.w(width).child(find).child(scrolling(u, key, "options", listbox.preserve_focus_on_press(true)))
}

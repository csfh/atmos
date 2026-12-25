//! The search field of the sidebar, and what it found.

use rune::tok::space;
use rune::{El, Key, KeyEvent, Tx, col, el, icon, row, text_input};

use super::focus::LANDING;
use super::keys::{PAGE, step, to_top};
use super::kit::{self, Ui, told_whole};
use super::sidebar::swatch;
use super::{BAR, icons};
use crate::pages::{self, Found, Look};
use crate::state::{AppState, Landing};
use crate::theme::{Paint, radius, type_};

/// What a search result has beside its words: its icon and the space around both.
pub(super) const BESIDE_FOUND: f32 = 4.0 * space::S2 + 16.0 + 10.0;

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

/// A name in the results of the search, with what it was found by standing out: all that was typed if it says
/// just that, "the" included, or else the words that tell. A name says nothing of keys.
pub(super) fn found_by(p: Paint, name: &str, query: &str, least: usize) -> El {
    let query = if pages::only_keys(query).is_some() { "" } else { query };
    let whole = name.to_lowercase().contains(&query.trim().to_lowercase());
    kit::marked(p, name, &if whole { query.to_string() } else { pages::telling(query) }, least)
}

/// A setting that search found, with the page it is on.
pub(super) fn found_item(u: &Ui, found: Found, room: f32) -> El {
    let (p, row_key) = (u.p, found.row());
    // Its section, too, as a page may be called the same as what is on it.
    let place = match found.section {
        section if section.is_empty() || section == found.name() || section == found.hub.label() => {
            found.hub.label().to_string()
        }
        // They are in a group that is called like the page.
        section if found.is_service() => section.to_string(),
        section => format!("{} / {section}", found.hub.label()),
    };
    let query = &u.s.search_query;
    let fits = |words: &str| rune::text::advance(words, type_::CAPTION) <= room;
    let why = pages::found_in(&found, query, fits);
    // Only one of them where there is no room for both: the page, unless the other is what was looked for. Its
    // icon is that of the page, and the tooltip has all of it.
    let by_section = || !pages::marks(found.section, &pages::telling(query), 5).is_empty();
    let shown = match &why {
        Some((part, _)) => part.clone(),
        None if fits(&place) => place.clone(),
        None if found.thing.is_none() && fits(found.section) && by_section() => found.section.to_string(),
        None => found.hub.label().to_string(),
    };
    let page = || icon(icons::hub(found.hub), 16.0).key("icon").color(p.text_tertiary);
    let picture = match found.thing.as_ref().map(|thing| &thing.look) {
        Some(Look::App(file)) => kit::app_icon(u.s, file, el().key("icon").size(16.0, 16.0).a11y_hidden()),
        Some(Look::Theme(palette)) => Some(swatch(p, *palette)),
        Some(Look::All) => Some(icon(&icons::SEARCH, 16.0).key("icon").color(p.text_tertiary)),
        Some(Look::Page | Look::Keys(_)) | None => None,
    };
    let spoken = format!("{}, in {place}", found.name());
    let place = why.as_ref().map_or(place.clone(), |(_, sentence)| format!("{place}: {sentence}."));
    // What was looked for is the keys. They are all on the same page.
    let (place, shown, spoken) = match found.thing.as_ref().map(|thing| &thing.look) {
        Some(Look::Keys(keys)) => {
            let keys = kit::keys_said(keys);
            // By itself it could be anything: that of "Volume up" is called the same.
            let alone = !keys.contains(" + ") && !keys.contains(" or ");
            let keys = if alone { format!("{keys} key") } else { keys };
            let within = found.key == Found::own_shortcuts().key;
            let keys = if within { format!("{keys} in Atmos") } else { keys };
            (keys.clone(), keys.clone(), format!("{}, {keys}", found.name()))
        }
        _ => (place, shown, spoken),
    };
    // Where it would be matters less than that there is none.
    let missing = pages::missing_here(u.s, &found);
    let (place, shown, spoken) = match &missing {
        Some(none) => (format!("{none}. In {place}"), none.clone(), format!("{spoken}: {none}")),
        None => (place, shown, spoken),
    };
    let name_color = if missing.is_some() { p.t.text_secondary } else { p.t.text };
    let by_keys = found.is_shortcut() && !found.is_all();
    // A section is found by its name, too.
    let query = if found.thing.is_some() || missing.is_some() { "" } else { &u.s.search_query };
    let below = found_by(p, &shown, query, 5).font(type_::CAPTION).color(p.t.text_secondary);
    row()
        .key(found.row())
        .w_full()
        .px(space::S2)
        .py(5.0)
        .gap(10.0)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(spoken)
        .press(p.t.press)
        .child(picture.unwrap_or_else(page))
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .a11y_hidden()
                .child(told_whole(
                    u,
                    found_by(p, found.name(), if found.is_all() { "" } else { &u.s.search_query }, 3)
                        .font(type_::BODY)
                        .color(name_color)
                        .wrap()
                        .max_lines(2),
                    &format!("{row_key} label"),
                    found.name(),
                    type_::BODY,
                ))
                .child(told_whole(
                    u,
                    // Without its last key a shortcut says nothing.
                    if by_keys { below.wrap().max_lines(2) } else { below.truncate() },
                    &format!("{row_key} page"),
                    &place,
                    type_::CAPTION,
                )),
        )
        .on_press(move |s: &mut AppState| s.go(&found))
}

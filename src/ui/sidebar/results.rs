//! What the search in the sidebar found.

use rune::tok::space;
use rune::{Color, El, col, el, icon, row, text};

use super::field::clear_search;
use super::group_label;
use super::hubs::nav_item;
use crate::pages::{self, Found, Look};
use crate::state::AppState;
use crate::theme::{Paint, Palette, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{self, Pressed as _, Ui, pointable, told_whole};

/// What a search result has beside its words: its icon and the space around both.
pub(super) const BESIDE: f32 = 4.0 * space::S2 + 16.0 + 10.0;

/// What was found, in groups, or that nothing was.
pub(super) fn all(u: &Ui, mut list: El, width: f32, room: f32) -> El {
    let (s, p) = (u.s, u.p);
    let found = s.found();
    if found.is_empty() {
        let (none, keys) = s.nothing_found();
        let why = if keys { format!("{none}.") } else { format!("{none}. Try another word.") };
        let packages = kit::button(p, "search-packages", "Search packages", kit::Weight::Plain, true)
            .pressed(AppState::search_packages);
        let again = kit::button(p, "search-again", "Clear search", kit::Weight::Quiet, true).pressed(clear_search);
        let words = kit::empty(p, &icons::SEARCH, "No results", &why, width - 4.0 * space::S2 - p.hair).a11y_hidden();
        // What there is on this machine is only now being read, and mostly there in a moment.
        let reading = pages::THINGS.iter().any(|table| u.reading(*table));
        let words = words.enter_delay(if reading { 0.4 } else { 0.0 });
        list = list.child(
            col()
                .key("no-match")
                .w_full()
                .items_center()
                .px(space::S2)
                .py(space::S6)
                .gap(space::S3)
                .child(words)
                .child(
                    col().key("ways").items_center().gap(space::S1).children((!keys).then_some(packages)).child(again),
                ),
        );
    }
    let highlighted = s.highlighted(&found);
    let many = found.iter().filter(|found| found.key.is_some() && found.thing.is_none()).count() == pages::MOST;
    // Only heard: whoever sees the list needs no count.
    let said = match found.iter().filter(|found| !found.is_all()).count() {
        0 => s.nothing_found().0,
        1 => "1 result".into(),
        n if many => format!("The {n} best matches"),
        n => format!("{n} results"),
    };
    let said = kit::heard(said);
    let (mut on_pages, mut on_settings) = (Vec::new(), Vec::new());
    let (mut on_things, mut on_keys, mut on_services) = (Vec::new(), Vec::new(), Vec::new());
    // The groups stand in the order of what was found, as the arrow keys go by that.
    let mut order = Vec::new();
    for (i, found) in found.into_iter().enumerate() {
        let (row, on, page) = (found.row(), i == highlighted, found.key.is_none());
        let (thing, keys, service) = (found.thing.is_some(), found.is_shortcut(), found.is_service());
        let item = if page { nav_item(u, found.hub, false, (false, room)) } else { found_item(u, found, room) };
        // The keyboard stays in the search field. The arrows and the pointer move one highlight.
        let item = item
            .role("option")
            .focusable(false)
            .focus_selected(on)
            .fill(if on { p.selected } else { Color::TRANSPARENT })
            .hover(Color::TRANSPARENT);
        let (name, into) = match () {
            () if page => ("Pages", &mut on_pages),
            () if keys => ("Keyboard shortcuts", &mut on_keys),
            () if service => ("Services", &mut on_services),
            () if thing => ("On this machine", &mut on_things),
            () => ("Settings", &mut on_settings),
        };
        if !order.contains(&name) {
            order.push(name);
        }
        into.push(pointable(item, |s| &mut s.search.row, row));
    }
    let group = |name: &str, rows: Vec<El>| {
        let heading = group_label(p, name).a11y_hidden();
        let group = col().key(format!("found {name}")).role("group").label(name).w_full().gap(1.0);
        let at = order.iter().position(|of| *of == name);
        at.map(|at| (at, group.child(heading).children(rows)))
    };
    let mut groups = [
        group("Pages", on_pages),
        group("Settings", on_settings),
        group("On this machine", on_things),
        group("Keyboard shortcuts", on_keys),
        group("Services", on_services),
    ];
    groups.sort_by_key(|group| group.as_ref().map(|(at, _)| *at));
    list = list
        .role("listbox")
        .label("Search results")
        .gap(14.0)
        .children(groups.into_iter().flatten().map(|(_, group)| group));
    if many {
        let more = format!("These are the {} best matches. Type more to narrow them down.", pages::MOST);
        list = list.child(
            text(more).key("many").font(type_::CAPTION).color(p.t.text_secondary).mx(space::S2).wrap().a11y_hidden(),
        );
    }
    list.child(said)
}

/// A name in the results of the search, with what it was found by standing out: all that was typed if it says
/// just that, "the" included, or else the words that tell. A name says nothing of keys.
pub(super) fn found_by(p: Paint, name: &str, query: &str, least: usize) -> El {
    let query = if pages::only_keys(query).is_some() { "" } else { query };
    let whole = name.to_lowercase().contains(&query.trim().to_lowercase());
    kit::marked(p, name, &if whole { query.to_string() } else { pages::telling(query) }, least)
}

/// A setting that search found, with the page it is on.
fn found_item(u: &Ui, found: Found, room: f32) -> El {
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
    let query = &u.s.search.query;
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
    let query = if found.thing.is_some() || missing.is_some() { "" } else { &u.s.search.query };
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
                    found_by(p, found.name(), if found.is_all() { "" } else { &u.s.search.query }, 3)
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

/// A theme as small as an icon: its accent on its background.
fn swatch(p: Paint, palette: Palette) -> El {
    let q = Paint::new(palette, false, 1.0 / p.hair).round_as(p);
    row()
        .key("icon")
        .size(16.0, 16.0)
        .center()
        .radius(p.corner(5.0))
        .fill(q.t.bg)
        .border(p.hair, p.t.card_border)
        .a11y_hidden()
        .child(el().key("accent").size(8.0, 8.0).radius(4.0).fill(q.accent))
}

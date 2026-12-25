//! The sidebar with the pages, as a list or folded to icons.

use rune::tok::space;
use rune::{Color, El, Key, KeyEvent, Mods, ScrollSpec, Side, Tx, col, el, icon, row, text};

use super::finding::{BESIDE_FOUND, clear_search, found_by, found_item, search_field};
use super::keys::{on_key, scroll, to_top};
use super::kit::{self, Pressed, TIP_DELAY, Ui, pointable, tipped, tipped_with, told_whole};
use super::window::hairline;
use super::{BAR, RAIL, icons};
use crate::hub::{Hub, NavGroup};
use crate::pages;
use crate::state::{AppState, Pages};
use crate::theme::{Paint, Palette, radius, type_};
use crate::ui::kit::Ringed as _;

/// The button that folds the sidebar to icons, and opens it again.
pub(super) fn fold(u: &Ui) -> El {
    const KEY: &str = "fold-sidebar";
    let folded = u.s.prefs.folded;
    let word = if folded { "Expand the sidebar" } else { "Collapse the sidebar" };
    let button =
        kit::icon_button(u.p, KEY, &icons::SIDEBAR, word, 28.0).expanded(!folded).pressed_tx(|s: &mut AppState, tx| {
            // The names and the icons alone would be seen through each other.
            tx.instant();
            s.fold_sidebar(false);
            s.note_focus(Some(KEY));
        });
    tipped_with(u, button, KEY, word, "Ctrl + B", (Side::Bottom, TIP_DELAY))
}

pub(super) fn sidebar(u: &Ui, width: f32) -> El {
    let (s, p) = (u.s, u.p);
    let (folded, room) = (width <= RAIL, width - BESIDE_FOUND);
    let mut list = col().key("nav").w_full().px(space::S2).pt(space::S2).pb(space::S3);
    let listed = !s.searching() || folded;
    let list_at = u.cx.layout_with("nav-scroll", |[_, y, _, h]| (y, h));
    s.pages_room.set(list_at.map(|(_, h)| h));
    let open = u.cx.layout_with(&format!("nav-{}", s.active_hub.slug()), |[_, y, _, h]| (y, y + h));
    s.page_row.set(list_at.zip(open).map(|((top, _), (from, to))| (from - top, to - top)));
    s.pages_shown.set(listed.then_some(if folded { Pages::Folded } else { Pages::Named }));
    if listed {
        // Tab comes to the open page alone, and goes on from there. The arrows open the others.
        list = list.role("tablist").label("Pages").focus_group().gap(if folded { space::S2 } else { 14.0 });
        for &group in NavGroup::ALL {
            let mut items =
                col().key(format!("nav-group-{}", group.label())).role("group").label(group.label()).w_full().gap(1.0);
            if folded {
                if group != NavGroup::Overview {
                    items = items.child(hairline(p, "edge").mb(space::S2));
                }
            } else {
                items = items.child(group_label(p, group.label()).a11y_hidden());
            }
            list = list.child(
                items.children(Hub::in_group(group).map(|hub| nav_item(u, hub, s.active_hub == hub, (folded, room)))),
            );
        }
    } else {
        let found = s.found();
        if found.is_empty() {
            let (none, keys) = s.nothing_found();
            let why = if keys { format!("{none}.") } else { format!("{none}. Try another word.") };
            let packages = kit::button(p, "search-packages", "Search packages", kit::Weight::Plain, true)
                .pressed(AppState::search_packages);
            let again = kit::button(p, "search-again", "Clear search", kit::Weight::Quiet, true).pressed(clear_search);
            let words =
                kit::empty(p, &icons::SEARCH, "No results", &why, width - 4.0 * space::S2 - p.hair).a11y_hidden();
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
                        col()
                            .key("ways")
                            .items_center()
                            .gap(space::S1)
                            .children((!keys).then_some(packages))
                            .child(again),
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
            into.push(pointable(item, |s| &mut s.found_row, row));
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
                text(more)
                    .key("many")
                    .font(type_::CAPTION)
                    .color(p.t.text_secondary)
                    .mx(space::S2)
                    .wrap()
                    .a11y_hidden(),
            );
        }
        list = list.child(said);
    }

    let mut bar = col().key("sidebar").w(width).h_full().fill(p.sidebar);
    if folded {
        bar = bar.child(
            row().key("search-row").h(BAR).w_full().px(space::S2).center_y().child(
                tipped_with(
                    u,
                    rail_button(p, "search-open", "Search settings", false),
                    "search-open",
                    "Search settings",
                    "/",
                    (Side::Right, 0.0),
                )
                .pressed(AppState::open_search)
                .child(icon(&icons::SEARCH, 18.0).key("icon").color(p.t.text_secondary).group_color(p.t.text)),
            ),
        );
    } else {
        bar = bar.child(search_field(u));
    }
    bar.child(
        col()
            .key("nav-scroll")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(18.0)
            .scroll_margin(space::S6)
            .on_scroll_offset({
                let scrolled = s.pages_scrolled.clone();
                move |at| scrolled.set([at.offset[1], at.max[1]])
            })
            .child(list),
    )
}

fn group_label(p: Paint, name: &str) -> El {
    text(name).key("group-label").font(type_::CAPTION).color(p.text_tertiary).ml(space::S2).mb(space::S1)
}

/// Names a button of the folded sidebar beside it: below, the name would cover the next one.
pub(super) fn named(u: &Ui, button: El, key: &str, name: &str) -> El {
    tipped(u, button, key, name, (Side::Right, 0.0))
}

/// A sidebar row with only an icon.
fn rail_button(p: Paint, key: &str, label: &str, active: bool) -> El {
    let button = row()
        .key(key)
        .h(34.0)
        .w_full()
        .center()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(label)
        .focusable(true)
        .ringed(p, key)
        .press(p.t.press);
    if active { button.fill(p.selected) } else { button.hover(p.t.hover) }
}

/// How many things need attention, beside the name of the page that lists them.
pub(super) fn trouble_count(p: Paint, troubles: usize) -> El {
    text(troubles.to_string()).key("count").font(type_::CAPTION).color(p.danger).a11y_hidden()
}

fn nav_item(u: &Ui, hub: Hub, active: bool, (folded, room): (bool, f32)) -> El {
    let (p, key) = (u.p, format!("nav-{}", hub.slug()));
    let item = kit::starred_page(u, &key, hub, rail_button(p, &key, hub.label(), active));
    let item = if active { item.fill(p.selected) } else { item };
    let mut item = item
        .role("tab")
        .focus_selected(active)
        .on_hover(move |s: &mut AppState| s.near = vec![hub])
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
            // The group presses what the arrows come to.
            if std::mem::take(&mut s.stepping) {
                s.walk(hub);
                tx.instant();
            } else {
                to_top(s, Some(hub), tx);
                s.open(hub);
                s.clear_search();
            }
        })
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| match ev.key {
            Key::Enter if ev.mods == Mods::default() => {
                s.open(hub);
                s.clear_search();
                true
            }
            // The group would take these for arrows alone.
            Key::Left | Key::Right if ev.mods.alt => on_key(s, ev, tx),
            Key::Text(ref t) if t == " " => scroll(s, ev, tx),
            _ => {
                s.stepping = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End)
                    && !ev.mods.shift;
                false
            }
        })
        .child(
            icon(icons::hub(hub), if folded { 18.0 } else { 16.0 })
                .key("icon")
                .color(if active { p.accent_text } else { p.t.text_secondary })
                .group_color(if active { p.accent_text } else { p.t.text }),
        );
    let troubles = if hub == Hub::Sentinel { pages::troubles(u.s) } else { 0 };
    if troubles > 0 {
        item = item.description(pages::need_attention(troubles));
    }
    if folded {
        // At the corner of the icon, with a rim that sets it off. It isn't named as the number is, or it would
        // turn into that as the window gets wider: a red bar on the way.
        let dot = || el().key("trouble-dot").size(9.0, 9.0).absolute(27.0, 6.0).radius(4.5);
        let dot = (troubles > 0).then(|| dot().fill(p.danger).border(1.5, p.sidebar).a11y_hidden());
        // The dot alone doesn't say what it is for.
        let name = match troubles {
            0 => hub.label().to_string(),
            n => format!("{}: {}", hub.label(), pages::need_attention(n)),
        };
        return named(u, item.children(dot), &key, &name);
    }
    let count = (troubles > 0)
        .then(|| row().key("trouble").grow(1.0).justify_end().a11y_hidden().child(trouble_count(p, troubles)));
    let query = &u.s.search_query;
    let label = found_by(p, hub.label(), query, 3).key("label").font(type_::BODY).color(p.t.text).a11y_hidden();
    // Why a page is among the results, where its name doesn't say it.
    let fits = |words: &str| rune::text::advance(words, type_::CAPTION) <= room;
    let about = if u.s.searching() { pages::told_by(hub, query, fits) } else { None };
    item = item.h(if about.is_some() { 41.0 } else { 29.0 }).justify_start().px(space::S2).gap(10.0);
    let Some(about) = about else {
        let item = item.child(label).children(count);
        // Nor does the number.
        return match troubles {
            0 => item,
            n => tipped(u, item, &key, &pages::need_attention(n), (Side::Right, TIP_DELAY)),
        };
    };
    let below = found_by(p, &about, query, 5).font(type_::CAPTION).color(p.t.text_secondary).truncate().a11y_hidden();
    let below = told_whole(u, below, &format!("{key} about"), &about, type_::CAPTION);
    item.description(about).child(col().key("labels").shrink().min_w(0.0).child(label).child(below)).children(count)
}

/// A theme as small as an icon: its accent on its background.
pub(super) fn swatch(p: Paint, palette: Palette) -> El {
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

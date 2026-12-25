//! The pages in the sidebar, as a list or folded to icons.

use rune::tok::space;
use rune::{El, Key, KeyEvent, Mods, Side, Tx, col, el, icon, memo, row, text};

use super::group_label;
use super::results::found_by;
use crate::hub::{Hub, NavGroup};
use crate::pages;
use crate::state::AppState;
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;
use crate::ui::keys::{on_key, scroll, to_top};
use crate::ui::kit::{self, Ringed as _, TIP_DELAY, Ui, tipped, told_whole};
use crate::ui::window::hairline;

/// All pages. They look the same nearly every time the window is drawn, so they are only made again when something
/// that they show or do is another. A sixth of the time that takes is saved with that.
pub(super) fn all(u: &Ui, list: El, (folded, room): (bool, f32)) -> El {
    let s = u.s;
    let own = |key: Option<&String>| key.is_some_and(|key| key.starts_with("nav-"));
    // A tooltip and a menu are laid over the window by what they are about, each time it is made.
    if own(s.tip.as_ref()) || own(s.context.as_ref().and_then(|menu| menu.row.as_ref())) {
        return groups(u, list, (folded, room));
    }
    let favorites: Vec<Hub> = s.prefs.favorites().collect();
    let shown = (s.active_hub, folded, room.to_bits(), pages::troubles(s), favorites);
    memo("nav", (u.p, shown, s.tip_left.is_some()), || groups(u, list, (folded, room)))
}

/// The pages in their groups.
fn groups(u: &Ui, mut list: El, (folded, room): (bool, f32)) -> El {
    let (s, p) = (u.s, u.p);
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
    list
}

/// Names a button of the folded sidebar beside it: below, the name would cover the next one.
fn named(u: &Ui, button: El, key: &str, name: &str) -> El {
    tipped(u, button, key, name, (Side::Right, 0.0))
}

/// A sidebar row with only an icon.
pub(super) fn rail_button(p: Paint, key: &str, label: &str, active: bool) -> El {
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
pub(in crate::ui) fn trouble_count(p: Paint, troubles: usize) -> El {
    text(troubles.to_string()).key("count").font(type_::CAPTION).color(p.danger).a11y_hidden()
}

pub(super) fn nav_item(u: &Ui, hub: Hub, active: bool, (folded, room): (bool, f32)) -> El {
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

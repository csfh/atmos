//! The pages in the sidebar, as a list or folded to icons.

use atmos_protocol::Hub;
use rune::tok::space;
use rune::{El, Key, KeyEvent, Mods, Side, Tx, col, icon, memo, text};

use super::attention::{count_at_end, dot};
use super::group_label;
use super::rail::{named, rail_button};
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::icons;
use crate::ui::keys::{on_key, scroll, to_top};
use crate::ui::kit::{self, TIP_DELAY, Ui, tipped};

/// All pages. They look the same nearly every time that the window is drawn, so they are only made again when
/// something that they show or do has changed. That saves a sixth of the time that it takes to draw it.
pub(super) fn all(u: &Ui, list: El, folded: bool) -> El {
    let s = u.s;
    let own = |key: Option<&String>| key.is_some_and(|key| key.starts_with("nav-"));
    // A tooltip and a menu are laid over the window by what they are about, each time it is made.
    if own(s.tips.on.as_ref()) || own(s.menu.context.as_ref().and_then(|menu| menu.row.as_ref())) {
        return groups(u, list, folded);
    }
    let attention: Vec<_> = s.feed.frame().attention.iter().map(|(page, of)| (page.as_str(), of.count)).collect();
    let shown = (s.active_hub, folded, attention, s.starred());
    memo("nav", (u.p, shown, s.tips.left.is_some()), || groups(u, list, folded))
}

/// The pages in their groups.
fn groups(u: &Ui, list: El, folded: bool) -> El {
    // Tab comes to the open page alone, and goes on from there. The arrows open the others.
    let list = list.role("tablist").label("Pages").focus_group().gap(if folded { space::S2 } else { 14.0 });
    list.children(Hub::GROUPS.iter().enumerate().map(|(i, &(name, pages))| {
        let heading = match folded {
            false => Some(group_label(u.p, name).a11y_hidden()),
            true => (i > 0).then(|| kit::hairline(u.p, "edge").mb(space::S2)),
        };
        let group = col().key(format!("nav-group-{name}")).role("group").label(name).w_full().gap(1.0);
        group.children(heading).children(pages.iter().map(|&hub| if folded { icon_of(u, hub) } else { line(u, hub) }))
    }))
}

/// A page by its icon alone.
fn icon_of(u: &Ui, hub: Hub) -> El {
    let key = format!("nav-{}", hub.slug());
    let attention = u.s.feed.frame().attention.get(hub.slug());
    // The dot alone doesn't say what it is for.
    let name = match attention {
        Some(of) => format!("{}: {}", hub.label(), of.says),
        None => hub.label().into(),
    };
    named(u, page_button(u, hub, 18.0, u.s.active_hub == hub).children(attention.map(|_| dot(u.p))), &key, &name)
}

/// A page by its icon and its name.
fn line(u: &Ui, hub: Hub) -> El {
    let p = u.p;
    let name = text(hub.label()).key("label").font(type_::BODY).color(p.t.text).a11y_hidden();
    let line =
        page_button(u, hub, 16.0, u.s.active_hub == hub).h(29.0).justify_start().px(space::S2).gap(10.0).child(name);
    // Nor does the number say it.
    match u.s.feed.frame().attention.get(hub.slug()) {
        Some(of) => {
            let line = line.child(count_at_end(p, of));
            tipped(u, line, &format!("nav-{}", hub.slug()), &of.says, (Side::Right, TIP_DELAY))
        }
        None => line,
    }
}

/// What opens a page, with its icon in this size.
pub(super) fn page_button(u: &Ui, hub: Hub, size: f32, active: bool) -> El {
    let (s, p, key) = (u.s, u.p, format!("nav-{}", hub.slug()));
    let item = kit::starred_page(u, &key, hub, rail_button(p, &key, hub.label(), active));
    let item = if active { item.fill(p.selected) } else { item };
    let item = item
        .role("tab")
        .focus_selected(active)
        .on_hover(move |s: &mut AppState| s.feed.near(&[hub]))
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| pressed(s, hub, tx))
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| heard(s, hub, ev, tx))
        .child(
            icon(icons::hub(hub), size)
                .key("icon")
                .color(if active { p.accent_text } else { p.t.text_secondary })
                .group_color(if active { p.accent_text } else { p.t.text }),
        );
    match s.feed.frame().attention.get(hub.slug()) {
        Some(of) => item.description(of.says.clone()),
        None => item,
    }
}

fn pressed(s: &mut AppState, hub: Hub, tx: &mut Tx) {
    // The group presses what the arrows come to.
    if std::mem::take(&mut s.sidebar.stepping) {
        s.walk(hub);
        tx.instant();
    } else {
        to_top(s, hub, tx);
        s.open(hub);
        s.clear_search();
    }
}

fn heard(s: &mut AppState, hub: Hub, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Enter if ev.mods == Mods::default() => {
            s.open(hub);
            s.clear_search();
            true
        }
        // The group would take these for arrows alone.
        Key::Left | Key::Right if ev.mods.alt => on_key(s, ev, tx),
        Key::Text(ref t) if t == " " => scroll(s, ev, tx),
        _ => {
            let steps = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End);
            s.sidebar.stepping = steps && !ev.mods.shift;
            false
        }
    }
}

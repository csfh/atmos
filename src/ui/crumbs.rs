//! Where the open page is among the others, at the top of the window.

use atmos_protocol::Hub;
use rune::tok::space;
use rune::{Align, El, Tx, col, icon, row, text};

use super::icons;
use super::keys::to_top;
use super::kit::{self, Ui};
use super::sidebar::trouble_count;
use crate::state::AppState;
use crate::theme::type_;

/// What the menu is called among those that can be open.
pub const MENU: &str = "pages";
const TRIGGER: &str = "page-menu";
/// The room beside a name, which the fill of the trigger needs.
const ASIDE: f32 = 6.0;

/// The group of a page: what it is called, and its pages.
fn group_of(hub: Hub) -> (&'static str, &'static [Hub]) {
    Hub::GROUPS.iter().copied().find(|(_, pages)| pages.contains(&hub)).unwrap_or_default()
}

/// The group of the open page and its name. The name opens a menu of the pages beside it, which has their names
/// where the sidebar has only icons.
pub fn breadcrumb(u: &Ui) -> El {
    let (hub, p) = (u.s.active_hub, u.p);
    let (group, _) = group_of(hub);
    let crumbs = row().key("breadcrumb").gap(space::S1).center_y();
    // A group may be called like its page.
    if group == hub.label() {
        return crumbs.child(page(u));
    }
    let group = text(group).key("group-label").font(type_::BODY).color(p.t.text_secondary);
    let slash = text("/").key("slash").font(type_::BODY).color(p.text_tertiary).a11y_hidden();
    crumbs.child(group.ml(ASIDE).mr(ASIDE - 2.0)).child(slash).child(page(u))
}

/// The name of the open page, and what opens the menu.
fn page(u: &Ui) -> El {
    let (s, p, hub) = (u.s, u.p, u.s.active_hub);
    let name = text(hub.label()).key("active-hub-label").font(type_::STRONG).color(p.t.text);
    if s.shows_menu(MENU) {
        menu(u);
    }
    kit::menu_trigger(u, TRIGGER, MENU)
        .h(kit::CONTROL)
        .pl(ASIDE)
        .pr(2.0)
        .gap(2.0)
        .center_y()
        .label(format!("{}, one of the pages under {}", hub.label(), group_of(hub).0))
        .child(name)
        .child(icon(&icons::CHEVRON_DOWN, 12.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

fn menu(u: &Ui) {
    let (label, pages) = group_of(u.s.active_hub);
    let menu = col()
        .key("pages-menu")
        .role("menu")
        .label(label)
        // Up, Down and letters move in it.
        .focus_group()
        .w(200.0)
        .padding(4.0)
        .gap(1.0)
        .children(pages.iter().map(|&hub| item(u, hub)));
    kit::drop_menu(u, TRIGGER, Align::Start, menu);
}

fn item(u: &Ui, hub: Hub) -> El {
    let (p, on) = (u.p, hub == u.s.active_hub);
    let tint = if on { p.accent_text } else { p.t.text_secondary };
    let check = || icon(&icons::CHECK, 14.0).key("check").color(p.accent_text).a11y_hidden();
    let attention = u.s.feed.frame().attention.get(hub.slug());
    let item = kit::menu_item(p, &format!("page-{}", hub.slug()), hub.label(), true);
    let item = match attention {
        Some(attention) => item.description(attention.says.clone()),
        None => item,
    };
    item.role("menuitemradio")
        .checked(on)
        .focus_selected(on)
        .gap(10.0)
        // It is read by the time that it is opened.
        .on_hover(move |s: &mut AppState| s.feed.near(&[hub]))
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
            s.overlay = None;
            to_top(s, hub, tx);
            s.open(hub);
        })
        .child(icon(icons::hub(hub), 16.0).key("icon").color(tint).a11y_hidden())
        .child(text(hub.label()).key("name").font(type_::LABEL).color(p.t.text).grow(1.0).min_w(0.0).a11y_hidden())
        .children(attention.map(|attention| trouble_count(p, attention.count)))
        .children(on.then(check))
}

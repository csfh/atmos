//! Where the open page is among the others, at the top of the window.

use rune::tok::space;
use rune::{Align, El, KeyEvent, Tx, col, icon, row, text};

use crate::hub::Hub;
use crate::pages;
use crate::state::{AppState, Overlay};
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{self, Ringed as _, Ui};

/// What the menu is called among those that can be open.
pub const MENU: &str = "pages";
const TRIGGER: &str = "group";

/// The group of the open page and its name. The group opens a menu of its pages, which has their names where the
/// sidebar has only icons.
pub fn breadcrumb(u: &Ui) -> El {
    let (hub, p) = (u.s.active_hub, u.p);
    let crumbs = row().key("breadcrumb").gap(space::S1).center_y();
    // Input is alone in being called like its group.
    if hub.group().label() == hub.label() {
        return crumbs.child(group(u, text(hub.label()).key("active-hub-label").font(type_::STRONG).color(p.t.text)));
    }
    let name = text(hub.group().label()).key("group-label").font(type_::BODY).color(p.t.text_secondary);
    let slash = text("/").key("slash").font(type_::BODY).color(p.text_tertiary).a11y_hidden();
    let page = text(hub.label()).key("active-hub-label").font(type_::STRONG).color(p.t.text);
    crumbs.child(group(u, name)).child(slash).child(page.ml(4.0))
}

fn group(u: &Ui, name: El) -> El {
    let (s, p) = (u.s, u.p);
    let open = matches!(&s.overlay, Some(Overlay::Menu(of)) if of == MENU);
    if open {
        menu(u);
    }
    row()
        .key(TRIGGER)
        .h(kit::CONTROL)
        .pl(6.0)
        .pr(2.0)
        .gap(2.0)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(format!("Pages under {}", s.active_hub.group().label()))
        .expanded(open)
        .focusable(true)
        .ringed(p, TRIGGER)
        .fill(kit::trigger_fill(p, None, open))
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press(open_menu)
        .on_key(|s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let opens = kit::opens_menu(ev);
            if opens && !tx.key_repeat() {
                open_menu(s);
            }
            opens
        })
        .child(name)
        .child(icon(&icons::CHEVRON_DOWN, 12.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

fn open_menu(s: &mut AppState) {
    s.overlay = Some(Overlay::Menu(MENU.into()));
}

fn menu(u: &Ui) {
    let (active, p) = (u.s.active_hub, u.p);
    let items = Hub::in_group(active.group()).map(|hub| {
        let on = hub == active;
        let tint = if on { p.accent_text } else { p.t.text_secondary };
        let check = icon(&icons::CHECK, 14.0).key("check").color(p.accent_text).a11y_hidden();
        let troubles = if hub == Hub::Sentinel { pages::troubles(u.s) } else { 0 };
        let count = (troubles > 0).then(|| super::trouble_count(p, troubles));
        let item = kit::menu_item(p, &format!("page-{}", hub.slug()), hub.label(), true);
        let item = if troubles > 0 { item.description(pages::need_attention(troubles)) } else { item };
        item.role("menuitemradio")
            .checked(on)
            .focus_selected(on)
            .gap(10.0)
            // It is read by the time that it is opened.
            .on_hover(move |s: &mut AppState| s.near = vec![hub])
            .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                s.overlay = None;
                if !on {
                    super::to_top(s, Some(hub), tx);
                    s.open(hub);
                }
            })
            .child(icon(icons::hub(hub), 16.0).key("icon").color(tint).a11y_hidden())
            .child(text(hub.label()).key("name").font(type_::LABEL).color(p.t.text).grow(1.0).min_w(0.0).a11y_hidden())
            .children(count)
            .children(on.then_some(check))
    });
    let menu = col()
        .key("pages-menu")
        .role("menu")
        .label(active.group().label())
        // Up, Down and letters move in it.
        .focus_group()
        .w(200.0)
        .padding(4.0)
        .gap(1.0)
        .children(items);
    kit::drop_menu(u, TRIGGER, Align::Start, menu);
}

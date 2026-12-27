//! Menus that do things, rather than set one.

use rune::tok::space;
use rune::{Align, Color, El, Side, Vec2, row};

use super::MENU_GAP;
use crate::state::AppState;
use crate::theme::Paint;
use crate::ui::kit::surfaces::{floating, pops, scrim};
use crate::ui::kit::{CONTROL, Ui};

/// Opens a menu below the button `trigger`, from its left or its right edge. It is closed by all that closes others.
pub fn drop_menu(u: &Ui, trigger: &str, from: Align, menu: El) {
    let menu = menu.fill(u.p.menu).focus_return(trigger).modal(true, |s: &mut AppState| s.overlay = None);
    let origin = if matches!(from, Align::End) { 1.0 } else { 0.0 };
    let menu = pops(floating(u.p, menu), Vec2::new(origin, 0.0), -space::S2);
    let mut layer = u.layer.borrow_mut();
    layer.push(scrim(&format!("{trigger}-scrim"), Color::TRANSPARENT));
    layer.push(menu.anchored_fit(trigger, Side::Bottom, from, MENU_GAP));
}

/// One line of a menu that does things, rather than set one.
pub fn menu_item(p: Paint, key: &str, label: &str, can: bool) -> El {
    let item = row()
        .key(key)
        .role("menuitem")
        .label(label)
        .min_h(CONTROL)
        .w_full()
        .px(space::S2)
        .center_y()
        .radius(p.corner(5.0))
        .focusable(true)
        .disabled(!can);
    if can { item.focus_highlight(p.selected).press(p.t.press) } else { item.opacity(0.5) }
}

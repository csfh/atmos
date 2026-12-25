//! What can be done with a text, in a menu where it is right-clicked, as everywhere else.

mod context_menu;
mod offers;
mod text_field;

use rune::tok::space;
use rune::{Align, Color, El, Side, Vec2, col, el, row, text};

pub use context_menu::{
    ContextMenu, about, context_menu, copied_value, copyable, level_row, more_button, starred_page,
};
pub use offers::{Act, Offer, Offered, Pressing, app_offers, dock_offers, entry_offers, hiding, page_offers};
pub use text_field::{Edit, EditMenu, Editing};

use super::surfaces::{floating, pops, scrim};
use super::{CONTROL, Ui};
use crate::state::AppState;
use crate::theme::{Paint, type_};

const WIDTH: f32 = 180.0;
const PAD: f32 = 4.0;

/// Where the menu points to: where the field was pressed.
const POINT: &str = "edit-point";

/// The line between two groups of a menu.
fn edge(p: Paint) -> El {
    el().key("edge").h(p.hair).mx(-PAD).my(3.0).fill(p.t.separator).a11y_hidden()
}

/// One line of the menu, `on` with the highlight.
fn item(u: &Ui, (name, shortcut, key): (&str, &str, &str), color: Color, can: bool, on: bool) -> El {
    let p = u.p;
    let item = row()
        .key(key)
        .role("menuitem")
        .label(name)
        .h(CONTROL)
        .w_full()
        .px(space::S2)
        .center_y()
        .justify_between()
        .radius(p.corner(5.0))
        .disabled(!can)
        .child(text(name).key("name").font(type_::LABEL).color(color).a11y_hidden())
        .child(text(shortcut).key("shortcut").font(type_::HINT).color(p.t.text_secondary).a11y_hidden());
    if can { item.fill(if on { p.selected } else { Color::TRANSPARENT }).press(p.t.press) } else { item.opacity(0.5) }
}

/// The menu, and what it stands in, which closes it with a press beside it. What is selected stays so.
fn parts(u: &Ui, close: fn(&mut AppState), items: Vec<El>) -> (El, El) {
    /// Reaches over the whole window from wherever the menu is.
    const FAR: f32 = 10_000.0;
    let p = u.p;
    let beside = scrim("edit-scrim", Color::TRANSPARENT)
        .absolute(-FAR, -FAR)
        .size(2.0 * FAR, 2.0 * FAR)
        .on_press(close)
        .on_secondary_press(move |s: &mut AppState, _, _| close(s));
    let list = col().key("edit-menu").role("menu").label("Edit").w(WIDTH).padding(PAD).gap(1.0).fill(p.menu);
    (floating(p, list.children(items)), el().key("edit-layer").keeps_text_selection().child(beside))
}

/// Puts it at [`POINT`], over all else.
fn put(u: &Ui, place: El) {
    let place = pops(place, Vec2::new(0.0, 0.0), 0.0).anchored(POINT, Side::Bottom, Align::Start, 0.0);
    *u.top.borrow_mut() = Some(place);
}

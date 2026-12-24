//! What can be done with the text in a field, in a menu where it is right-clicked, as everywhere else.

use std::rc::Rc;

use rune::tok::space;
use rune::{Align, Color, El, Key, KeyEvent, Side, TextEdit, Tx, Vec2, col, el, row, text};

use super::surfaces::{floating, pops, scrim};
use super::{CONTROL, Ui};
use crate::state::AppState;
use crate::theme::type_;

const WIDTH: f32 = 180.0;
const PAD: f32 = 4.0;

/// Where the menu points to: where the field was pressed.
const POINT: &str = "edit-point";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl Edit {
    pub const ALL: [Edit; 4] = [Edit::Cut, Edit::Copy, Edit::Paste, Edit::SelectAll];

    /// Its name, its shortcut and its key.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Edit::Cut => ("Cut", "Ctrl+X", "edit-cut"),
            Edit::Copy => ("Copy", "Ctrl+C", "edit-copy"),
            Edit::Paste => ("Paste", "Ctrl+V", "edit-paste"),
            Edit::SelectAll => ("Select all", "Ctrl+A", "edit-all"),
        }
    }

    /// Whether it would do anything. A password is never copied, as with the keys.
    fn can(self, edit: &TextEdit, fixed: bool) -> bool {
        let selected = !edit.selected().is_empty() && !edit.is_secure();
        match self {
            Edit::Cut => selected && !fixed,
            Edit::Copy => selected,
            Edit::Paste => !fixed,
            Edit::SelectAll => edit.selected().len() < edit.text.len(),
        }
    }
}

/// The open menu of a text field.
#[derive(Clone, PartialEq, Debug)]
pub struct EditMenu {
    /// The key of the field.
    pub field: String,
    /// Where in the box of the field it was asked for.
    at: (f32, f32),
    /// What is highlighted.
    on: Option<Edit>,
}

type Access = Rc<dyn Fn(&mut AppState) -> &mut TextEdit>;
type Change = Rc<dyn Fn(&mut AppState, &mut Tx)>;

/// A text field: its text, and what goes with a change of it, by whatever means.
#[derive(Clone)]
pub struct Editing {
    key: String,
    edit: Access,
    change: Change,
    /// It can only be read for now.
    fixed: bool,
}

impl Editing {
    pub fn new(
        key: &str,
        edit: impl Fn(&mut AppState) -> &mut TextEdit + 'static,
        change: impl Fn(&mut AppState, &mut Tx) + 'static,
    ) -> Editing {
        Editing { key: key.into(), edit: Rc::new(edit), change: Rc::new(change), fixed: false }
    }

    /// One of the fields that the state has by key.
    pub fn of(key: &str, change: impl Fn(&mut AppState, &mut Tx) + 'static) -> Editing {
        let own = key.to_string();
        Editing::new(key, move |s| s.field(&own), change)
    }

    pub fn fixed(self, fixed: bool) -> Editing {
        Editing { fixed, ..self }
    }

    fn open<'a>(&self, s: &'a AppState) -> Option<&'a EditMenu> {
        s.editing.as_ref().filter(|menu| menu.field == self.key)
    }

    /// The input of the field, which hears `keys`. While the menu is open the keyboard stays in it, so that
    /// what is selected can be seen, and moves the highlight of the menu.
    pub fn input(
        &self,
        s: &AppState,
        input: El,
        keys: impl Fn(&mut AppState, &KeyEvent, &mut Tx) -> bool + 'static,
    ) -> El {
        let (own, change) = (self.clone(), self.change.clone());
        let input = input.on_input_change(move |s: &mut AppState, tx: &mut Tx| change(s, tx)).on_input_key(
            move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
                own.open(s).is_some() && own.hears(s, ev, tx) || keys(s, ev, tx)
            },
        );
        match self.open(s).and_then(|menu| menu.on) {
            Some(on) => input.active_descendant(on.words().2),
            None => input,
        }
    }

    /// Whether the menu took the key. One that it has no use for closes it, and does what it always does.
    fn hears(&self, s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let fixed = self.fixed;
        let edit = (self.edit)(s);
        let can: Vec<Edit> = Edit::ALL.into_iter().filter(|does| does.can(edit, fixed)).collect();
        let Some(menu) = &mut s.editing else { return false };
        let at = menu.on.and_then(|on| can.iter().position(|does| *does == on));
        let last = can.len().saturating_sub(1);
        let to = match (&ev.key, at) {
            (Key::Modifier { .. }, _) => return false,
            (Key::Down, Some(at)) => (at + 1).min(last),
            (Key::Up, Some(at)) => at.saturating_sub(1),
            (Key::Down | Key::Home, _) => 0,
            (Key::Up | Key::End, _) => last,
            (Key::Escape, _) => {
                s.editing = None;
                return true;
            }
            (Key::Enter, Some(_)) => {
                if let Some(does) = menu.on {
                    self.perform(s, does, tx);
                }
                return true;
            }
            _ => {
                s.editing = None;
                return false;
            }
        };
        menu.on = can.get(to).copied();
        tx.instant();
        true
    }

    fn perform(&self, s: &mut AppState, does: Edit, tx: &mut Tx) {
        s.editing = None;
        let edit = (self.edit)(s);
        match does {
            Edit::Copy => tx.copy(edit.selected()),
            Edit::Cut => {
                tx.copy(edit.selected());
                edit.insert("");
                (self.change)(s, tx);
            }
            // Into the field with the keyboard, which is this one.
            Edit::Paste => tx.request_paste(),
            Edit::SelectAll => edit.set_selection(0, edit.text.len()),
        }
    }

    /// Has the box of the field open the menu, and shows it while it is open.
    pub fn menu(&self, u: &Ui, edit: Option<&TextEdit>, field: El) -> El {
        let own = self.clone();
        let field = field.on_secondary_press_local(move |s: &mut AppState, at: rune::PointerEvent, _: &mut Tx| {
            // The keyboard goes there too, as with any other press.
            let edit = (own.edit)(s);
            if !edit.focused {
                s.leave_fields();
                (own.edit)(s).focused = true;
            }
            s.editing = Some(EditMenu { field: own.key.clone(), at: (at.x, at.y), on: None });
        });
        let Some((menu, edit)) = self.open(u.s).zip(edit) else { return field };
        self.show(u, menu, edit);
        field.child(el().key(POINT).absolute(menu.at.0, menu.at.1).size(1.0, 1.0).a11y_hidden())
    }

    fn show(&self, u: &Ui, menu: &EditMenu, edit: &TextEdit) {
        /// Reaches over the whole window from wherever the menu is.
        const FAR: f32 = 10_000.0;
        let p = u.p;
        let items = Edit::ALL.map(|does| {
            let (name, shortcut, key) = does.words();
            let can = does.can(edit, self.fixed);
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
                .child(text(name).key("name").font(type_::LABEL).color(p.t.text).a11y_hidden())
                .child(text(shortcut).key("shortcut").font(type_::HINT).color(p.t.text_secondary).a11y_hidden());
            if !can {
                return item.opacity(0.5);
            }
            let own = self.clone();
            let item = item
                .fill(if menu.on == Some(does) { p.selected } else { Color::TRANSPARENT })
                .press(p.t.press)
                .on_press_tx(move |s: &mut AppState, tx: &mut Tx| own.perform(s, does, tx));
            item.on_hover_change(move |s: &mut AppState, inside, _| {
                if let Some(menu) = &mut s.editing {
                    menu.on = inside.then_some(does);
                }
            })
        });
        let close = |s: &mut AppState| s.editing = None;
        let beside = scrim("edit-scrim", Color::TRANSPARENT)
            .absolute(-FAR, -FAR)
            .size(2.0 * FAR, 2.0 * FAR)
            .on_press(close)
            .on_secondary_press(move |s: &mut AppState, _, _| close(s));
        let edge = el().key("edge").h(p.hair).mx(-PAD).my(3.0).fill(p.t.separator).a11y_hidden();
        let [cut, copy, paste, all] = items;
        let list = col()
            .key("edit-menu")
            .role("menu")
            .label("Edit")
            .w(WIDTH)
            .padding(PAD)
            .gap(1.0)
            .fill(p.menu)
            .child(cut)
            .child(copy)
            .child(paste)
            .child(edge)
            .child(all);
        let place = el().key("edit-layer").keeps_text_selection().child(beside).child(floating(p, list));
        let place = pops(place, Vec2::new(0.0, 0.0), 0.0).anchored(POINT, Side::Bottom, Align::Start, 0.0);
        *u.top.borrow_mut() = Some(place);
    }
}

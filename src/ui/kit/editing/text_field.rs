//! A text field with its menu.

use std::rc::Rc;

use rune::{El, Key, KeyEvent, TextEdit, Tx, el};

use super::{POINT, edge, item, parts, put};
use crate::state::AppState;
use crate::ui::kit::Ui;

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
    pub(super) fn can(self, edit: &TextEdit, fixed: bool) -> bool {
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
    pub(super) at: (f32, f32),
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
        s.menu.editing.as_ref().filter(|menu| menu.field == self.key)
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
        let Some(menu) = &mut s.menu.editing else { return false };
        let at = menu.on.and_then(|on| can.iter().position(|does| *does == on));
        let last = can.len().saturating_sub(1);
        let to = match (&ev.key, at) {
            (Key::Modifier { .. }, _) => return false,
            (Key::Down, Some(at)) => (at + 1).min(last),
            (Key::Up, Some(at)) => at.saturating_sub(1),
            (Key::Down | Key::Home, _) => 0,
            (Key::Up | Key::End, _) => last,
            (Key::Escape, _) => {
                s.menu.editing = None;
                return true;
            }
            (Key::Enter, Some(_)) => {
                if let Some(does) = menu.on {
                    self.perform(s, does, tx);
                }
                return true;
            }
            _ => {
                s.menu.editing = None;
                return false;
            }
        };
        menu.on = can.get(to).copied();
        tx.instant();
        true
    }

    fn perform(&self, s: &mut AppState, does: Edit, tx: &mut Tx) {
        s.menu.editing = None;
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
            s.menu.editing = Some(EditMenu { field: own.key.clone(), at: (at.x, at.y), on: None });
        });
        let Some((menu, edit)) = self.open(u.s).zip(edit) else { return field };
        self.show(u, menu, edit);
        field.child(el().key(POINT).absolute(menu.at.0, menu.at.1).size(1.0, 1.0).a11y_hidden())
    }

    fn show(&self, u: &Ui, menu: &EditMenu, edit: &TextEdit) {
        let items = Edit::ALL.map(|does| {
            let item = item(u, does.words(), u.p.t.text, does.can(edit, self.fixed), menu.on == Some(does));
            if !does.can(edit, self.fixed) {
                return item;
            }
            let own = self.clone();
            item.on_press_tx(move |s: &mut AppState, tx: &mut Tx| own.perform(s, does, tx)).on_hover_change(
                move |s: &mut AppState, inside, _| {
                    if let Some(menu) = &mut s.menu.editing {
                        menu.on = inside.then_some(does);
                    }
                },
            )
        });
        let [cut, copy, paste, all] = items;
        // The keyboard stays in the field.
        let (list, place) = parts(u, |s| s.menu.editing = None, vec![cut, copy, paste, edge(u.p), all]);
        put(u, place.child(list));
    }
}

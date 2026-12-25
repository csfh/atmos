//! What can be done with a text, in a menu where it is right-clicked, as everywhere else.

use std::rc::Rc;

use rune::tok::space;
use rune::{Align, Color, El, Key, KeyEvent, Side, TextEdit, Tx, Vec2, col, el, row, text};

use super::menus::{opens_menu, trigger_fill};
use super::rows::copy_hidden;
use super::surfaces::{floating, pops, scrim};
use super::tips::{TIP_DELAY, tipped};
use super::{CONTROL, Ui, icon_button, star_words};
use crate::hub::Hub;
use crate::metrics::{Action, Call, Metric, State, Value};
use crate::pages;
use crate::prefs::Prefs;
use crate::scale::Scale;
use crate::state::{AppState, Lever};
use crate::theme::{Paint, type_};
use crate::ui::icons;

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
        let items = Edit::ALL.map(|does| {
            let item = item(u, does.words(), u.p.t.text, does.can(edit, self.fixed), menu.on == Some(does));
            if !does.can(edit, self.fixed) {
                return item;
            }
            let own = self.clone();
            item.on_press_tx(move |s: &mut AppState, tx: &mut Tx| own.perform(s, does, tx)).on_hover_change(
                move |s: &mut AppState, inside, _| {
                    if let Some(menu) = &mut s.editing {
                        menu.on = inside.then_some(does);
                    }
                },
            )
        });
        let [cut, copy, paste, all] = items;
        // The keyboard stays in the field.
        let (list, place) = parts(u, |s| s.editing = None, vec![cut, copy, paste, edge(u.p), all]);
        put(u, place.child(list));
    }
}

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

/// What a menu does to what was right-clicked.
#[derive(Clone, PartialEq, Debug)]
pub enum Offer {
    /// Does what a button of the row does.
    Press(Act),
    Copy(String),
    /// Copies what may be a password or key.
    CopyHidden(String),
    /// Makes a page a favorite, or no longer.
    Star(Hub),
    /// Moves a favorite up (-1) or down (1).
    Move(Hub, isize),
    /// Adds an app to the dock, or removes it.
    Pin(Call),
    /// Has an app of the dock go to this place.
    MoveApp(String, usize),
    /// Sets a slider.
    Level(Lever, f64),
    /// Asks for the value of a slider, which has this name.
    Type(Lever, String),
}

/// What a button of a row does.
#[derive(Clone)]
pub struct Act {
    /// What it is called, and the key of the button.
    pub does: String,
    pub own: String,
    /// Whether it can for now.
    pub can: bool,
    /// It takes something away.
    pub danger: bool,
    pub run: Pressing,
}

pub type Pressing = Rc<dyn Fn(&mut AppState, &mut Tx)>;

impl PartialEq for Act {
    fn eq(&self, other: &Act) -> bool {
        (&self.does, &self.own, self.can) == (&other.does, &other.own, other.can)
    }
}

impl std::fmt::Debug for Act {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} by {}", self.does, self.own)
    }
}

/// What the buttons of a row do around the rest of its menu. What takes something away comes last, far from the
/// pointer.
fn amid(acts: Vec<Act>, rest: impl IntoIterator<Item = Offered>) -> Vec<Offered> {
    let (last, first): (Vec<_>, Vec<_>) = acts.into_iter().partition(|act| act.danger);
    let offered = |act: Act| (act.does.clone(), "", Offer::Press(act.clone()), act.can);
    first.into_iter().map(offered).chain(rest).chain(last.into_iter().map(offered)).collect()
}

impl Offer {
    /// Those next to each other that are alike have no line between them.
    fn like(&self, other: &Offer) -> bool {
        let kind = |offer: &Offer| match offer {
            Offer::Copy(_) | Offer::CopyHidden(_) => 0,
            Offer::Move(..) | Offer::MoveApp(..) => 1,
            Offer::Star(_) | Offer::Pin(_) => 2,
            Offer::Level(..) | Offer::Type(..) => 3,
            Offer::Press(_) => 4,
        };
        kind(self) == kind(other)
    }
}

/// What it is called, its shortcut, what it does, and whether it can for now.
pub type Offered = (String, &'static str, Offer, bool);

/// The open menu of what was right-clicked: a text, an entry of a list, or a page in the sidebar. An entry may have a
/// button for it as well.
#[derive(Clone, PartialEq, Debug)]
pub struct ContextMenu {
    offers: Vec<Offered>,
    /// The row that it is about, if it is all of one.
    pub row: Option<String>,
    /// Where in the window it was asked for, unless that was with a button.
    at: Option<(f32, f32)>,
    /// What had the keyboard, and has it again afterwards. It is the button that opened it.
    from: Option<String>,
}

/// Lets a text be selected and copied, by keys or in a menu. `words` are all of it, also where it is cut off.
/// Its key is alone in the window.
pub fn copyable(p: Paint, key: &str, words: &str, line: El) -> El {
    // Without the spaces that keep two words on a line.
    let clean = |text: &str| text.replace('\u{a0}', " ");
    let (own, words) = (key.to_string(), words.to_string());
    line.key(key)
        .selectable(true)
        .selection_color(p.accent.alpha(0.3))
        .selection_copy(move |selected| Some(clean(selected.text())))
        .on_secondary_press(move |s: &mut AppState, at, tx: &mut Tx| {
            let part = tx.text_selection().and_then(|all| {
                let here = all.texts().iter().any(|text| text.key() == Some(&own) && text.is_selected());
                here.then(|| clean(all.text()))
            });
            // With nothing selected it is about all of it, which is shown.
            let text = part.unwrap_or_else(|| {
                tx.select_all_text(own.clone());
                words.clone()
            });
            s.context = Some(ContextMenu {
                offers: vec![("Copy".into(), "Ctrl+C", Offer::Copy(text), true)],
                row: None,
                at: Some((at.x, at.y)),
                from: tx.focused().map(Into::into),
            });
        })
}

/// Lets the name of an entry be copied, and what stands below it, and does what its buttons do.
pub fn entry_offers(words: Copied, acts: Vec<Act>) -> Vec<Offered> {
    amid(acts, copies(words))
}

/// The same for one whose value may be a password or key.
pub fn hiding(offers: Vec<Offered>, value: &str) -> Vec<Offered> {
    let hide = |offer| match offer {
        Offer::Copy(text) if text == value => Offer::CopyHidden(text),
        other => other,
    };
    offers.into_iter().map(|(does, shortcut, offer, can)| (does, shortcut, hide(offer), can)).collect()
}

/// The name of an entry, and what else of it can be copied, with what that is called.
type Copied<'a> = (&'a str, (&'static str, &'a str));

fn copies((name, (does, other)): Copied) -> Vec<Offered> {
    // The keys copy what is selected, and not a row.
    let offers = [("Copy name", name), (does, other)].into_iter().filter(|(_, text)| !text.trim().is_empty());
    offers.map(|(does, text)| (does.into(), "", Offer::Copy(text.into()), true)).collect()
}

/// [`entry_offers`] for an installed app, which can be added to the dock, or removed from it. Not where there is no
/// dock.
pub fn app_offers(u: &Ui, id: &str, words: Copied, acts: Vec<Act>) -> Vec<Offered> {
    let known = matches!(u.s.metrics.get(Metric::DockPinned).state, State::Ok | State::Stale);
    let pin = known.then(|| {
        let there = u.s.docked().iter().any(|other| other == id);
        let (does, action) =
            if there { ("Remove from the dock", Action::DockUnpin) } else { ("Add to the dock", Action::DockPin) };
        (does.into(), "", Offer::Pin(Call::new(action).with("id", id)), !u.s.alone())
    });
    amid(acts, pin.into_iter().chain(copies(words)))
}

/// [`entry_offers`] for the app at this place of the dock, of so many, which can be moved among them.
pub fn dock_offers(u: &Ui, (id, at, count): (&str, usize, usize), words: Copied, acts: Vec<Act>) -> Vec<Offered> {
    let to = |does: &str, shortcut, by: isize| {
        let to = at.checked_add_signed(by).filter(|to| *to < count);
        (does.into(), shortcut, Offer::MoveApp(id.into(), to.unwrap_or(at)), to.is_some() && !u.s.alone())
    };
    let moves = [to("Move up", "Alt+Up", -1), to("Move down", "Alt+Down", 1)];
    amid(acts, moves.into_iter().chain(copies(words)))
}

/// Lets the value that a row shows be copied from anywhere on it, and not only from the few letters it has. `does`
/// says so.
pub fn copied_value(u: &Ui, key: &str, does: &str, value: &str, row: El) -> El {
    // Without the spaces that keep two words on a line.
    let value = value.trim().replace('\u{a0}', " ");
    let offers = (!value.is_empty()).then(|| (does.into(), "", Offer::Copy(value), true));
    about(u, key, offers.into_iter().collect(), row)
}

/// Lets a page be made a favorite from the sidebar, without opening it.
pub fn starred_page(u: &Ui, key: &str, hub: Hub, row: El) -> El {
    let shortcut = if hub == u.s.active_hub { "Ctrl+D" } else { "" };
    let can = Prefs::can_be_favorite(hub);
    about(u, key, can.then(|| (star_words(u, hub).into(), shortcut, Offer::Star(hub), true)).into_iter().collect(), row)
}

/// A favorite can be moved among the others, or be taken off.
pub fn page_offers(u: &Ui, hub: Hub) -> Vec<Offered> {
    let to = |by| u.s.neighbor(hub, by).is_some();
    vec![
        ("Move up".into(), "Alt+Up", Offer::Move(hub, -1), to(-1)),
        ("Move down".into(), "Alt+Down", Offer::Move(hub, 1), to(1)),
        (star_words(u, hub).into(), "", Offer::Star(hub), true),
    ]
}

/// Lets the value of a slider be typed, and be what it is unless somebody changes it, where that is known.
pub fn level_row(u: &Ui, key: &str, lever: &Lever, label: &str, value: f64, row: El) -> El {
    if u.s.alone() {
        return row;
    }
    let usual = Scale::of(lever.metric).usual.map(|usual| {
        let does = format!("Reset to default ({})", pages::write(lever.metric, &Value::Number(usual)));
        (does, "", Offer::Level(lever.clone(), usual), value != usual)
    });
    let types = ("Type a value".into(), "Enter", Offer::Type(lever.clone(), label.into()), true);
    // The keyboard goes to the slider, for the arrows to go on from there.
    about_part(u, key, [types].into_iter().chain(usual).collect(), Some(lever.key()), row)
}

/// The button of a row that opens its menu, for what the row has no button of its own for. Its key is `own`, and
/// that of the row `key`.
pub fn more_button(u: &Ui, key: &str, own: &str, name: &str, offers: Vec<Offered>) -> El {
    const SAYS: &str = "More actions";
    let open = u.s.context.as_ref().is_some_and(|menu| menu.at.is_none() && menu.row.as_deref() == Some(key));
    let (row, trigger) = (key.to_string(), own.to_string());
    let opens = move |s: &mut AppState| {
        s.note_focus(Some(&trigger));
        let from = Some(trigger.clone());
        s.context = Some(ContextMenu { offers: offers.clone(), row: Some(row.clone()), at: None, from });
    };
    let by_key = opens.clone();
    let button = icon_button(u.p, own, &icons::MORE, &format!("{SAYS}: {name}"), CONTROL)
        .expanded(open)
        .fill(trigger_fill(u.p, None, open))
        .on_press(opens)
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let does = opens_menu(ev);
            if does && !tx.key_repeat() {
                by_key(s);
            }
            does
        });
    tipped(u, button, own, SAYS, (Side::Top, TIP_DELAY))
}

/// Has a row open a menu. While that is open the row is lit, to show which one it is about.
pub fn about(u: &Ui, key: &str, offers: Vec<Offered>, row: El) -> El {
    about_part(u, key, offers, None, row)
}

/// As [`about`], and gives the keyboard to `to` afterwards, if there is that.
fn about_part(u: &Ui, key: &str, offers: Vec<Offered>, to: Option<String>, row: El) -> El {
    if offers.is_empty() {
        return row;
    }
    let open = u.s.context.as_ref().is_some_and(|menu| menu.row.as_deref() == Some(key));
    let own = key.to_string();
    let row = if open { row.fill(u.p.t.hover) } else { row };
    row.on_secondary_press(move |s: &mut AppState, at, tx: &mut Tx| {
        s.context = Some(ContextMenu {
            offers: offers.clone(),
            row: Some(own.clone()),
            at: Some((at.x, at.y)),
            from: to.clone().or_else(|| tx.focused().map(Into::into)),
        });
    })
}

/// The menu of what was right-clicked while it is open, and where it points to. It has the keyboard, or Return
/// would press the button below it that had it before.
pub fn context_menu(u: &Ui) -> Option<El> {
    let menu = u.s.context.as_ref()?;
    let one = |(i, (does, shortcut, offer, can)): (usize, &Offered)| {
        let (key, offer) = (format!("offer-{i}"), offer.clone());
        // In red, as the button of the question that it asks.
        let danger = matches!(&offer, Offer::Press(act) if act.danger);
        let color = if danger { u.p.danger_menu } else { u.p.t.text };
        let item = item(u, (does, *shortcut, &key), color, *can, false);
        if !can {
            return item;
        }
        item.focusable(true).focus_highlight(if danger { u.p.danger_wash() } else { u.p.selected }).on_press_tx(
            move |s: &mut AppState, tx: &mut Tx| {
                s.context = None;
                match &offer {
                    Offer::Press(act) => {
                        (act.run)(s, tx);
                        s.asked_by = Some(act.own.clone());
                    }
                    Offer::Copy(text) => tx.copy(text.clone()),
                    Offer::CopyHidden(text) => copy_hidden(text, tx),
                    Offer::Star(hub) => s.star_from_afar(*hub),
                    Offer::Move(hub, by) => s.move_favorite(*hub, *by),
                    Offer::MoveApp(id, to) => s.move_app(id, *to),
                    Offer::Pin(call) => s.run(call),
                    Offer::Level(lever, to) => {
                        s.settle_nudge();
                        s.set_level(lever, *to);
                    }
                    Offer::Type(lever, label) => s.ask_value(lever, label),
                }
            },
        )
    };
    let mut items = Vec::new();
    for (i, offered) in menu.offers.iter().enumerate() {
        if i > 0 && !offered.2.like(&menu.offers[i - 1].2) {
            items.push(edge(u.p).key(format!("edge-{i}")));
        }
        items.push(one((i, offered)));
    }
    let needs = menu.offers.iter().map(|(does, shortcut, ..)| {
        let beside = if shortcut.is_empty() { 0.0 } else { space::S6 + rune::text::advance(shortcut, type_::HINT) };
        rune::text::advance(does, type_::LABEL) + beside + 2.0 * (space::S2 + PAD)
    });
    let width = needs.fold(WIDTH, f32::max).ceil();
    let (list, place) = parts(u, |s| s.context = None, items);
    let place =
        place.modal(true, |s: &mut AppState| s.context = None).child(list.label("Actions").w(width).focus_group());
    let place = match &menu.from {
        Some(from) => place.focus_return(from.as_str()),
        None => place,
    };
    let Some((x, y)) = menu.at else {
        let trigger = menu.from.as_deref()?;
        let place = pops(place, Vec2::new(1.0, 0.0), 0.0).anchored(trigger, Side::Bottom, Align::End, PAD);
        *u.top.borrow_mut() = Some(place);
        return None;
    };
    put(u, place);
    Some(el().key(POINT).absolute(x / u.zoom, y / u.zoom).size(1.0, 1.0).a11y_hidden())
}

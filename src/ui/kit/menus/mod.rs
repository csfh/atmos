//! Pickers and the menus they open.

mod option;
mod search;
mod typing;

use std::time::{Duration, Instant};

use rune::tok::space;
use rune::{Align, Color, El, Key, KeyEvent, Mods, Side, TextEdit, Tx, Vec2, col, icon, row, text};

pub use option::app_icon;
pub use search::MENU_FIND;

use super::surfaces::{floating, pops, scrim, with_scroll_bar};
use super::tips::told_whole;
use super::{CONTROL, Ringed, Ui, safe};
use crate::metrics::Offered;
use crate::state::{AppState, Overlay};
use crate::theme::{Paint, laid, radius, type_};
use crate::ui::icons;
use option::{has_icons, high_as, option_icon, option_key, option_row, tell_option, wrapped};
use search::{FIND, SEARCHED, search_menu};
use typing::{begins, letter, named_values};

const MENU_GAP: f32 = 4.0;

/// The widest a menu gets, which fits the narrowest window at the largest text size, and what an
/// option has beside its name. It is at least as wide as its button.
const MENU_MAX: f32 = 340.0;

/// A button that shows the chosen option and opens a menu of all of them.
pub fn picker(
    u: &Ui,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let p = u.p;
    let key = safe(key);
    let trigger_key = format!("{key}-trigger");
    let open = matches!(&u.s.overlay, Some(Overlay::Menu(of)) if *of == key);
    let chosen = options.iter().find(|o| o.value == now);
    let shown = chosen.map_or(now, |o| o.label.as_str());
    let picture = chosen.filter(|_| has_icons(&key, options)).map(|o| option_icon(p, u.s, &key, o));
    let (menu, many, chosen) = (key.clone(), options.len() > SEARCHED, now.to_string());
    let own = trigger_key.clone();
    // With what is typed on it, it opens where that leads. It chooses nothing by itself: one key
    // that went astray would set the time zone, or ask for a password.
    let opens = move |s: &mut AppState, typed: &str, at: Option<String>, tx: &mut Tx| {
        s.note_focus(Some(&own));
        let mut find = TextEdit::new(if many { typed } else { "" });
        find.set_selection(find.text.len(), find.text.len());
        find.focused = many;
        s.form.fields.insert(MENU_FIND.into(), find);
        s.menu.word = (!typed.is_empty() && !many).then(|| (typed.to_string(), Some(Instant::now())));
        s.overlay = Some(Overlay::Menu(menu.clone()));
        if let Some(at) = &at {
            tx.scroll_center_in_instant(format!("{menu}-menu"), option_key(at));
        }
        s.menu.pointed = at;
    };
    if open {
        open_menu(u, &key, label, options, now, choose);
    }
    let (types, names, now) = (opens.clone(), named_values(options), now.to_string());
    let from = names.iter().position(|(_, value)| *value == chosen);
    row()
        .key(trigger_key.clone())
        .h(CONTROL)
        .w(u.control_width())
        .pl(space::S3)
        .pr(space::S2)
        .gap(space::S2)
        .center_y()
        .justify_between()
        .radius(p.corner(radius::CONTROL))
        .fill(trigger_fill(p, Some(p.raised), open))
        .border(p.hair, p.t.card_border)
        .shadow(1.0, 1.0, p.t.shadow_soft)
        .role("combobox")
        .label(label)
        .a11y_value(shown)
        .expanded(open)
        .focusable(true)
        .ringed(p, &trigger_key)
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| opens(s, "", Some(chosen.clone()), tx))
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if opens_menu(ev) {
                if !tx.key_repeat() {
                    types(s, "", Some(now.clone()), tx);
                }
                return true;
            }
            let Some(typed) = letter(ev).filter(|typed| *typed != "/") else { return false };
            let at = begins(&names, typed, from);
            // A long one is searched for it.
            if !many && at.is_none() {
                return false;
            }
            types(s, typed, at.filter(|_| !many), tx);
            true
        })
        .child(row().key("now").gap(space::S2).center_y().shrink().min_w(0.0).children(picture).child(told_whole(
            u,
            text(shown).font(type_::LABEL).color(p.t.text).shrink().truncate().a11y_hidden(),
            &format!("{key} now"),
            shown,
            type_::LABEL,
        )))
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

/// What a button that opens a menu is filled with, over its own `fill`: as under the pointer for as long as the
/// menu is open, to show where it belongs. The layer around the menu keeps the pointer from it then.
pub fn trigger_fill(p: Paint, fill: Option<Color>, open: bool) -> Color {
    match fill {
        Some(fill) if open => laid(p.t.hover, fill),
        None if open => p.t.hover,
        fill => fill.unwrap_or(Color::TRANSPARENT),
    }
}

/// Whether a key opens the menu of the button that it is pressed on. Space does too, as it presses it.
pub fn opens_menu(ev: &KeyEvent) -> bool {
    matches!(ev.key, Key::Enter | Key::Up | Key::Down) && ev.mods == Mods::default()
}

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

fn open_menu(
    u: &Ui,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) {
    let p = u.p;
    let trigger = format!("{key}-trigger");
    let searched = options.len() > SEARCHED;
    let pictures = has_icons(key, options);
    let pick = move |s: &mut AppState, value: &str| {
        s.overlay = None;
        choose(s, value);
    };
    let menu = col()
        .key(format!("{key}-menu"))
        .label(label)
        .fill(p.menu)
        .focus_return(&trigger)
        .modal(true, |s: &mut AppState| s.overlay = None);
    let menu = floating(p, menu);
    let listbox = col()
        .role("listbox")
        .label(label)
        .w_full()
        .max_h(300.0)
        .min_h(0.0)
        .shrink()
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(12.0)
        .scroll_margin(12.0)
        // Not on the menu, whose shadow it would cut off.
        .clip_rounded(p.corner(radius::CARD));
    let list = col().key("options").w_full().padding(4.0).gap(1.0);
    let menu = if searched {
        search_menu(u, (key, label, options), now, menu, listbox, list, pick)
    } else {
        // It opens with the highlight on what is chosen, or on what was typed. Rune would show that
        // only at the first arrow, which then wouldn't move it, so it is drawn here until something
        // else has it.
        let start = u.s.menu.pointed.as_deref();
        let names = named_values(options);
        let rows = options.iter().enumerate().map(|(i, option)| {
            let on = option.value == now;
            let (pick, value) = (pick.clone(), option.value.clone());
            let row =
                option_row(p, option, pictures.then(|| option_icon(p, u.s, key, option)), on, (i, options.len()), None)
                    .focusable(true)
                    .focus_selected(option.value == start.unwrap_or(now))
                    .on_press(move |s: &mut AppState| pick(s, &value));
            if start == Some(option.value.as_str()) {
                return row.fill(p.selected);
            }
            row.focus_highlight(p.selected).on_hover(|s: &mut AppState| s.menu.pointed = None)
        });
        // The letters that opened it. When more follow, its options are built again: then the focus,
        // which can't be sent anywhere, goes to the one that they lead to.
        let typed = u.s.menu.word.as_ref().map_or("", |(typed, _)| typed);
        let held = if typed.is_empty() { "options".to_string() } else { safe(&format!("options {typed}")) };
        let list = list.key(held.clone());
        let listbox = listbox.focus_return(option_key(start.unwrap_or(now)));
        let listbox = listbox.focus_group().on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            /// Letters that follow each other this fast are one word.
            const PAUSE: Duration = Duration::from_secs(1);
            let typed = s.menu.word.as_ref().filter(|(_, at)| at.is_some_and(|at| at.elapsed() < PAUSE));
            let typed = typed.map_or(String::new(), |(typed, _)| typed.clone());
            // In the middle of a name a space is a part of it, and chooses nothing.
            let space = matches!(&ev.key, Key::Text(key) if key == " ") && !typed.is_empty();
            if let Some(more) = letter(ev).or(space.then_some(" ")) {
                let whole = format!("{typed}{more}");
                // The same one again leads on to the next option.
                let again = !space
                    && typed.to_lowercase().ends_with(&more.to_lowercase())
                    && begins(&names, &whole, None).is_none();
                let on = tx.focused().map(|key| key.to_string());
                let on = |value: &str| match &s.menu.pointed {
                    Some(pointed) => pointed == value,
                    None => on.as_ref().is_some_and(|key| *key == option_key(value)),
                };
                let now = names.iter().position(|(_, value)| on(value));
                match begins(&names, if again { more } else { &whole }, now) {
                    Some(to) => {
                        s.menu.pointed = Some(to);
                        s.menu.word = Some((whole, Some(Instant::now())));
                        tx.instant();
                    }
                    // What was typed until then still counts.
                    None if !typed.is_empty() => s.menu.word = Some((typed, Some(Instant::now()))),
                    None => {}
                }
                return true;
            }
            if let Some((_, at)) = &mut s.menu.word {
                *at = None;
            }
            // Enter and Space choose it, and Escape closes the menu.
            let moves = match &ev.key {
                Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => true,
                Key::Text(typed) => !typed.trim().is_empty(),
                _ => false,
            };
            if moves {
                s.menu.pointed = None;
                tx.instant();
            }
            false
        });
        menu.min_w(u.control_width()).max_w(MENU_MAX).child(scrolling(
            u,
            key,
            &held,
            listbox.child(list.children(rows)),
        ))
    };
    // The side is chosen for all options, so that searching them doesn't move the menu.
    let rows = if searched {
        options.len() as f32 * (high_as(options) + 1.0)
    } else {
        options.iter().map(|o| wrapped(&o.label, pictures) + 1.0).sum()
    };
    let rows = rows - 1.0 + 8.0;
    let find = if searched { FIND + p.hair } else { 0.0 };
    let height = rows.min(300.0) + find;
    let (side, room) = menu_side(u, &trigger, height);
    // It stands on what opened it, so its top, with the search field, would sink as results go.
    let menu = if searched && side == Side::Top { menu.min_h(height.min(room)) } else { menu };
    let (edge, slide) = if side == Side::Top { (1.0, space::S2) } else { (0.0, -space::S2) };
    let menu = pops(menu, Vec2::new(1.0, edge), slide).anchored_fit(trigger, side, Align::End, MENU_GAP);
    let mut layer = u.layer.borrow_mut();
    layer.push(scrim(&format!("{key}-scrim"), Color::TRANSPARENT));
    layer.push(menu);
    drop(layer);
    if searched {
        tell_option(u, key, options);
    }
}

/// The options of the menu of `key`, with a scroll bar where they are many. Pressing that leaves the keyboard
/// where it is.
fn scrolling(u: &Ui, key: &str, held: &str, listbox: El) -> El {
    with_scroll_bar(u, &format!("{key}-options-area"), "listbox", held, listbox).shrink().preserve_focus_on_press(true)
}

/// Lets the pointer take the highlight, which is what `highlight` holds, to `e`. Only by moving:
/// rows that scroll by under a pointer at rest must not take it from the arrow keys.
pub fn pointable(e: El, highlight: fn(&mut AppState) -> &mut Option<String>, to: String) -> El {
    e.on_pointer_move_local(move |s: &mut AppState, _, tx| {
        let now = highlight(s);
        if now.as_ref() == Some(&to) {
            tx.live_only();
        } else {
            *now = Some(to.clone());
        }
    })
}

/// Below the trigger, unless a menu this high only fits above it, or fits neither way and has
/// more room there.
fn menu_side(u: &Ui, trigger: &str, height: f32) -> (Side, f32) {
    let [_, top, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, f32::MAX]);
    let side = u.cx.window_layout_with(trigger, move |[_, y, _, h]| {
        let y = y - top;
        let (above, below) = (y - MENU_GAP - 8.0, window - 8.0 - (y + h + MENU_GAP));
        let up = below < height && (above >= height || above > below);
        if up { (Side::Top, above) } else { (Side::Bottom, below) }
    });
    side.unwrap_or((Side::Bottom, height))
}

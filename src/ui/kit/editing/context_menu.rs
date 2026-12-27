//! The menu of what was right-clicked.

use atmos_protocol::view::Slide;
use atmos_protocol::{Hub, Shortcut};
use rune::tok::space;
use rune::{Align, El, Side, Tx, Vec2, el};

use super::{PAD, POINT, WIDTH, edge, item, parts, put};
use crate::state::{AppState, ContextMenu, Offer, Offering, slider_key};
use crate::theme::{Paint, type_};
use crate::ui::icons;
use crate::ui::kit::menus::{opened_by_keys, trigger_fill};
use crate::ui::kit::rows::copy_hidden;
use crate::ui::kit::surfaces::pops;
use crate::ui::kit::tips::{TIP_DELAY, tipped};
use crate::ui::kit::{CONTROL, Ui, icon_button, star_words};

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
            s.menu.context = Some(ContextMenu {
                offers: vec![("Copy".into(), "Ctrl+C", Offer::Copy(text), true)],
                row: None,
                at: Some((at.x, at.y)),
                from: tx.focused().map(Into::into),
            });
        })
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
    let shortcut = if hub == u.s.active_hub { Shortcut::Favorite.keys() } else { "" };
    let star = (star_words(u, hub).into(), shortcut, Offer::Star(hub), !u.s.alone());
    about(u, key, hub.can_be_favorite().then_some(star).into_iter().collect(), row)
}

/// Lets the value of a slider be typed, and be what it is unless somebody changes it, where that is known.
pub fn level_row(u: &Ui, key: &str, slide: &Slide, value: f64, row: El) -> El {
    if u.s.alone() {
        return row;
    }
    let usual = slide.scale.usual.map(|usual| {
        let does = format!("Reset to default ({})", slide.scale.write.write(usual));
        (does, "", Offer::Level(slide.clone(), usual), value != usual)
    });
    let types = slide.asks.is_some().then(|| ("Type a value".into(), "Enter", Offer::Type(slide.clone()), true));
    // The keyboard goes to the slider, for the arrows to go on from there.
    about_part(u, key, types.into_iter().chain(usual).collect(), Some(slider_key(slide)), row)
}

/// The button of a row that opens its menu, for what the row has no button of its own for. Its key is `own`, and
/// that of the row `key`.
pub fn more_button(u: &Ui, key: &str, own: &str, name: &str, offers: Vec<Offering>) -> El {
    const SAYS: &str = "More actions";
    let open = u.s.menu.context.as_ref().is_some_and(|menu| menu.at.is_none() && menu.row.as_deref() == Some(key));
    let (row, trigger) = (key.to_string(), own.to_string());
    let opens = move |s: &mut AppState| {
        s.note_focus(Some(&trigger));
        let from = Some(trigger.clone());
        s.menu.context = Some(ContextMenu { offers: offers.clone(), row: Some(row.clone()), at: None, from });
    };
    let by_key = opens.clone();
    let button = icon_button(u.p, own, &icons::MORE, &format!("{SAYS}: {name}"), CONTROL)
        .expanded(open)
        .fill(trigger_fill(u.p, None, open))
        .on_press(opens);
    tipped(u, opened_by_keys(button, by_key), own, SAYS, (Side::Top, TIP_DELAY))
}

/// Has a row open a menu. While that is open the row is lit, to show which one it is about.
pub fn about(u: &Ui, key: &str, offers: Vec<Offering>, row: El) -> El {
    about_part(u, key, offers, None, row)
}

/// As [`about`], and gives the keyboard to `to` afterwards, if there is that.
fn about_part(u: &Ui, key: &str, offers: Vec<Offering>, to: Option<String>, row: El) -> El {
    if offers.is_empty() {
        return row;
    }
    let open = u.s.menu.context.as_ref().is_some_and(|menu| menu.row.as_deref() == Some(key));
    let own = key.to_string();
    let row = if open { row.fill(u.p.t.hover) } else { row };
    row.on_secondary_press(move |s: &mut AppState, at, tx: &mut Tx| {
        s.menu.context = Some(ContextMenu {
            offers: offers.clone(),
            row: Some(own.clone()),
            at: Some((at.x, at.y)),
            from: to.clone().or_else(|| tx.focused().map(Into::into)),
        });
    })
}

/// Does what a line of the menu offers.
fn does(s: &mut AppState, offer: &Offer, tx: &mut Tx) {
    match offer {
        Offer::Press(button, own) => {
            s.note_focus(Some(own));
            s.press(button, own, tx);
            s.form.asked_by = Some(own.clone());
        }
        Offer::Lead(to, own) => s.lead(to, own),
        Offer::Copy(text) => tx.copy(text.clone()),
        Offer::CopyHidden(text) => copy_hidden(text, tx),
        Offer::Star(hub) => s.star_from_afar(*hub),
        Offer::Move(hub, by) => s.move_favorite(*hub, *by),
        Offer::MoveRow { list, row, to } => s.move_row(list, row, *to),
        Offer::Level(slide, to) => {
            s.settle_nudge();
            s.set_level(slide, *to);
        }
        Offer::Type(slide) => s.ask_value(slide),
    }
}

/// One line of the menu, the `i`th.
fn line(u: &Ui, i: usize, (says, shortcut, offer, can): &Offering) -> El {
    let danger = offer.is_dangerous();
    let color = if danger { u.p.danger_menu } else { u.p.t.text };
    let keys = shortcut.replace(' ', "");
    let item = item(u, (says, &keys, &format!("offer-{i}")), color, *can, false);
    if !can {
        return item;
    }
    let offer = offer.clone();
    let item = item.focusable(true).focus_highlight(if danger { u.p.danger_wash() } else { u.p.selected });
    item.on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
        s.menu.context = None;
        does(s, &offer, tx);
    })
}

/// The menu of what was right-clicked while it is open, and where it points to. It has the keyboard, or Return
/// would press the button below it that had it before.
pub fn context_menu(u: &Ui) -> Option<El> {
    let menu = u.s.menu.context.as_ref()?;
    let mut items = Vec::new();
    for (i, offered) in menu.offers.iter().enumerate() {
        if i > 0 && !offered.2.like(&menu.offers[i - 1].2) {
            items.push(edge(u.p).key(format!("edge-{i}")));
        }
        items.push(line(u, i, offered));
    }
    let needs = menu.offers.iter().map(|(does, shortcut, ..)| {
        let beside = if shortcut.is_empty() { 0.0 } else { space::S6 + rune::text::advance(shortcut, type_::HINT) };
        rune::text::advance(does, type_::LABEL) + beside + 2.0 * (space::S2 + PAD)
    });
    let width = needs.fold(WIDTH, f32::max).ceil();
    let (list, place) = parts(u, |s| s.menu.context = None, items);
    let place =
        place.modal(true, |s: &mut AppState| s.menu.context = None).child(list.label("Actions").w(width).focus_group());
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

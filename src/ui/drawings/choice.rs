//! A card of a gallery.

use std::rc::Rc;

use atmos_protocol::view::{Button, Call, Choice, Gallery};
use rune::tok::space;
use rune::{Color, El, Side, Transition, col, row, text};

use crate::feed::Work;
use crate::state::{AppState, Offer, Offering, safe};
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{self, Pressed, Ringed, TIP_DELAY, Ui, icon_button, prose, tipped, told_whole};

/// How choosing this one goes, or how removing it does, and what to call that meanwhile.
fn going<'a>(u: &Ui<'a>, choose: &Call, choice: &Choice) -> (Option<&'a Work>, &'static str) {
    let removal = choice.removes.as_ref().and_then(|button| button.does.as_ref());
    match removal.and_then(|does| u.s.feed.work(&does.key)) {
        Some(work) if *work == Work::Busy || work.trouble().is_some() => (Some(work), "Removing…"),
        _ => (u.s.feed.attempt(choose), "Applying…"),
    }
}

/// Why a choice didn't take. It is over the picture, so that no card grows.
fn failure(u: &Ui, key: &str, reason: &str) -> El {
    let p = u.p;
    let words = prose(p, reason).font(type_::HINT).color(p.danger).wrap_anywhere().max_lines(4);
    let words = told_whole(u, words, &format!("{key} outcome"), &kit::bare(reason), type_::HINT);
    col()
        .key("failed")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .px(space::S2)
        .justify_center()
        .radius(p.corner(radius::CONTROL))
        .fill(p.t.card)
        .border(p.hair, p.t.card_border)
        .transition(Transition::opacity())
        .child(words.live_region(rune::LiveRegion::Polite))
}

/// The cross on a card of what was added, which removes it once that is confirmed.
fn cross(u: &Ui, own: &str, name: &str, removes: &Button) -> El {
    let (key, does) = (own.to_string(), removes.clone());
    let button = icon_button(u.p, own, &icons::CLOSE, &format!("{}: {name}", removes.label), 24.0);
    let button = button.pressed(move |s: &mut AppState| {
        s.note_focus(Some(&key));
        s.press_for(&does);
    });
    // No card is higher for having one, and the cross stays near the corner.
    tipped(u, button.my(-5.0).mr(-2.0), own, &removes.label, (Side::Top, TIP_DELAY))
}

/// What a right click on a card offers.
fn offers(key: &str, choose: &Call, choice: &Choice, can: bool) -> Vec<Offering> {
    let apply = Button { label: "Apply".into(), does: Some(choose.clone()), ..Button::default() };
    let act = |b: &Button, own: String, can| (b.label.clone(), "", Offer::Press(b.clone(), own), can);
    let removes = choice.removes.iter().map(|b| act(b, cross_key(key), can));
    let acts = std::iter::once(act(&apply, key.into(), can && !choice.on)).chain(removes).collect();
    kit::amid(acts, kit::copies([("Copy name", Offer::Copy(choice.name.clone()))]))
}

fn cross_key(card: &str) -> String {
    format!("{card} remove")
}

/// Something to choose by its looks. What was added can be removed. A right click offers the same.
pub(super) fn choice_card(u: &Ui, of: &Gallery, choice: &Choice, picture: El) -> El {
    let (p, on, name) = (u.p, choice.on, &*choice.name);
    let key = safe(&choice.key);
    let choose = Rc::new(Call::set(&of.setting, &*choice.value));
    let (work, says) = going(u, &choose, choice);
    let is_busy = work == Some(&Work::Busy);
    let failed = work.and_then(Work::trouble).map(|reason| failure(u, &key, reason));
    let called = text(name)
        .font(type_::LABEL)
        .color(if on { p.t.text } else { p.t.text_secondary })
        .group_color(p.t.text)
        .grow(1.0)
        .truncate()
        .a11y_hidden();
    let caption = row()
        .key("caption")
        .w_full()
        .px(space::S1)
        .pb(2.0)
        .gap(space::S2)
        .center_y()
        .child(told_whole(u, called, &format!("{key} name"), name, type_::LABEL))
        // Omarchy takes a moment, for a theme more than one.
        .children(is_busy.then(|| kit::working(p, says, type_::CAPTION)))
        .children(choice.removes.as_ref().map(|removes| cross(u, &cross_key(&key), name, removes)));
    let offers = offers(&key, &choose, choice, !u.s.alone() && !is_busy);
    let card = col()
        .key(&*key)
        .role("gridcell")
        .label(name)
        .checked(on)
        .focusable(true)
        .focus_selected(on)
        .ringed_at(if on { kit::CLEAR } else { 0.0 }, p, &key)
        .padding(6.0)
        .gap(space::S2)
        .radius(p.corner(radius::CARD))
        .fill(match on {
            // What a search led to.
            _ if u.s.arrival.seeks(&choice.key) => p.selected,
            true => p.t.card,
            false => Color::TRANSPARENT,
        })
        .border(if on { 2.0 } else { p.hair }, if on { p.accent } else { p.t.card_border })
        .hover(p.t.hover)
        .press_scale(0.98)
        .on_press(move |s: &mut AppState| {
            if !on {
                s.run(&choose);
            }
        })
        // Or its edge shows around the reason.
        .child(
            col()
                .key("picture")
                .w_full()
                .child(picture.opacity(if failed.is_some() { 0.0 } else { 1.0 }))
                .children(failed),
        )
        .child(caption);
    u.needs_service(&key, kit::about(u, &key, offers, card))
}

/// The cards of these, each with its picture. Whoever removes one goes on from the one beside it.
pub(super) fn choice_cards<'a>(
    u: &Ui,
    of: &Gallery,
    shown: &'a [&'a Choice],
    picture: impl Fn(&'a Choice) -> El,
) -> Vec<El> {
    let card = |(i, choice): (usize, &&'a Choice)| {
        let card = choice_card(u, of, choice, picture(choice));
        match shown.get(i + 1).or(shown[..i].last()) {
            Some(beside) => card.focus_return(safe(&beside.key)),
            None => card,
        }
    };
    shown.iter().enumerate().map(card).collect()
}

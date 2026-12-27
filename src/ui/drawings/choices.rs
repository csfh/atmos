//! A card to choose something by its looks.

use std::rc::Rc;

use rune::text::Icon;
use rune::tok::space;
use rune::{Color, El, Side, Transition, col, icon, row, text};

use crate::metrics::{Action, Call, Metric, Value, Work};
use crate::phrases::{bare, sentence};
use crate::state::{AppState, Dialog, Step, Target};
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{
    self, Pressed, Ringed, TIP_DELAY, Ui, icon_button, placeholder, prose, skeleton_line, tipped, told_whole,
};

/// A card while it isn't known yet what there is to choose. `picture` is as large as those to come.
pub(super) fn blank_card(p: Paint, key: String, picture: El) -> El {
    let name = skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0);
    let card = col().key(key).padding(6.0).gap(space::S2).radius(p.corner(radius::CARD));
    card.border(p.hair, p.t.card_border).child(placeholder(p, picture)).child(name)
}

/// What stands on a card that has no picture.
pub(super) fn no_picture(p: Paint, glyph: &'static Icon) -> El {
    icon(glyph, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden()
}

/// What is said over or under the cards, in line with their names.
pub(super) fn beside_cards(p: Paint, key: &str, words: El) -> El {
    let words = words.font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().shrink().min_w(0.0);
    row().key(key).w_full().px(space::S1).child(words)
}

/// How choosing `value` for a setting goes, if that is what was tried last.
pub(super) fn choosing<'a>(u: &Ui<'a>, metric: Metric, value: &str) -> Option<&'a Work> {
    let (tried, work) = u.s.metrics.attempt(metric)?;
    matches!(tried, Value::Text(tried) if tried == value).then_some(work)
}

/// Chooses `value`, unless it is in use.
pub(super) fn chooses(metric: Metric, value: String) -> impl Fn(&mut AppState) {
    move |s| {
        if s.metrics.text(metric) != Some(&value) {
            s.metrics.set(metric, Value::Text(value.clone()));
        }
    }
}

/// Whoever removes the card at `i` goes on from the one beside it.
pub(super) fn returning(card: El, keys: &[String], i: usize) -> El {
    match keys.get(i + 1).or(keys[..i].last()) {
        Some(beside) => card.focus_return(beside.as_str()),
        None => card,
    }
}

/// How removing something goes, or else how choosing it does, and what to call that meanwhile.
pub(super) fn removing<'a>(u: &Ui<'a>, removal: &Call, chosen: Option<&'a Work>) -> (Option<&'a Work>, &'static str) {
    match u.s.metrics.work(&removal.key()) {
        Some(going @ (Work::Busy | Work::Failed(..))) => (Some(going), "Removing…"),
        _ => (chosen, "Applying…"),
    }
}

/// Asks before it takes away a theme, a wallpaper, or an icon set that the user has added. `after` says what
/// happens to it, and `own` is the button that asks.
fn asks_to_remove(own: String, name: String, after: String, call: Call) -> impl Fn(&mut AppState) + Clone {
    move |s| {
        s.note_focus(Some(&own));
        s.ask(Dialog {
            title: match call.action {
                Action::AppearanceRemoveTheme => format!("Remove the theme {name}?"),
                Action::AppearanceRemoveIconSet => format!("Remove the icon set {name}?"),
                _ => format!("Remove the wallpaper {name}?"),
            },
            body: after.clone(),
            fields: Vec::new(),
            button: "Remove".into(),
            danger: true,
            target: Target::Run(call.clone()),
            step: Step::Asking,
        });
    }
}

/// Something to choose by its looks. `work` is how it is going, and what to call that meanwhile.
/// What was added can be removed: `removes` says what happens then, and does it. A right click offers the same.
pub(super) fn choice_card(
    u: &Ui,
    key: &str,
    (name, removes): (&str, Option<(String, Call)>),
    on: bool,
    preview: El,
    (work, going): (Option<&Work>, &str),
    pick: impl Fn(&mut AppState) + 'static,
) -> El {
    let p = u.p;
    let pick = Rc::new(pick);
    let act = |does: &str, can: bool, run: kit::Pressing| kit::Act {
        does: does.into(),
        own: format!("{key} {}", does.to_lowercase()),
        can: can && !u.s.alone() && work != Some(&Work::Busy),
        danger: false,
        run,
    };
    let mut acts = vec![act("Apply", !on, {
        let pick = pick.clone();
        Rc::new(move |s, _| pick(s))
    })];
    let extra = removes.map(|(after, call)| {
        let own = format!("{key} remove");
        let ask = asks_to_remove(own.clone(), name.into(), after, call);
        let asks = ask.clone();
        acts.push(kit::Act { danger: true, ..act("Remove", true, Rc::new(move |s, _| asks(s))) });
        let button = icon_button(p, &own, &icons::CLOSE, &format!("Remove: {name}"), 24.0);
        // No card is higher for having one, and the cross stays near the corner.
        tipped(u, button.my(-5.0).mr(-2.0).pressed(ask), &own, "Remove", (Side::Top, TIP_DELAY))
    });
    // Over the picture, so that no card grows.
    let failed = match work {
        Some(Work::Failed(reason, _)) => Some(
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
                .child(
                    told_whole(
                        u,
                        prose(p, &sentence(reason)).font(type_::HINT).color(p.danger).wrap_anywhere().max_lines(4),
                        &format!("{key} outcome"),
                        &bare(&sentence(reason)),
                        type_::HINT,
                    )
                    .live_region(rune::LiveRegion::Polite),
                ),
        ),
        _ => None,
    };
    // Omarchy takes a moment, for a theme more than one.
    let busy = (work == Some(&Work::Busy)).then(|| kit::working(p, going, type_::CAPTION));
    let card = col()
        .key(key)
        .role("gridcell")
        .label(name.to_string())
        .checked(on)
        .focusable(true)
        .focus_selected(on)
        .ringed_at(if on { kit::CLEAR } else { 0.0 }, p, key)
        .padding(6.0)
        .gap(space::S2)
        .radius(p.corner(radius::CARD))
        .fill(match on {
            // What a search led to.
            _ if u.s.arrival.sought.as_deref() == Some(key) => p.selected,
            true => p.t.card,
            false => Color::TRANSPARENT,
        })
        .border(if on { 2.0 } else { p.hair }, if on { p.accent } else { p.t.card_border })
        .hover(p.t.hover)
        .press_scale(0.98)
        .on_press(move |s: &mut AppState| pick(s))
        .child(
            col()
                .key("picture")
                .w_full()
                // Or its edge shows around the reason.
                .child(preview.opacity(if failed.is_some() { 0.0 } else { 1.0 }))
                .children(failed),
        )
        .child(
            row()
                .key("caption")
                .w_full()
                .px(space::S1)
                .pb(2.0)
                .gap(space::S2)
                .center_y()
                .child(told_whole(
                    u,
                    text(name)
                        .font(type_::LABEL)
                        .color(if on { p.t.text } else { p.t.text_secondary })
                        .group_color(p.t.text)
                        .grow(1.0)
                        .truncate()
                        .a11y_hidden(),
                    &format!("{key} name"),
                    name,
                    type_::LABEL,
                ))
                .children(busy)
                .children(extra),
        );
    kit::about(u, key, kit::entry_offers((name, ("", "")), acts), card)
}

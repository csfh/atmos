//! The bars that ask whether to keep a change.

use rune::tok::space;
use rune::{El, Transition, col, row, text};

use crate::metrics::{Action, AtmosChangesRow, Kind, Metric, Turn, Work};
use crate::pages;
use crate::phrases::{bare, sentence};
use crate::state::{AppState, page_key, safe};
use crate::theme::{radius, type_};
use crate::ui::kit::{Pressed, ROW_PAD, Ui, Weight, button, prose, told_whole};
use crate::ui::{LEAST, RAIL};

/// Changes on trial, each with the time it has left. They are taken back when it runs out.
///
/// Like [`gone`], they show only where the page has made room.
pub fn trials(u: &Ui, now_ms: f64, hidden: f32) -> El {
    let trials = u.s.metrics.trials();
    // The keys answer the one that ends first.
    let after: Vec<_> = (0..trials.len()).map(|i| after_trial(u.s, &trials, i)).collect();
    let bars = trials.into_iter().zip(after).enumerate();
    let bars = bars.map(|(i, (trial, after))| ask_to_keep(u, &trial, now_ms, i == 0).focus_return(after));
    let room = col().key("trials-room").clip_rounded(0.0).children(bars);
    // Nobody may miss what is undone unless they answer.
    if hidden > 0.0 { room.w(LEAST.0 - RAIL - u.p.hair - hidden).sticky_left(0.0) } else { room.w_full() }
}

/// What gets the focus when a bar goes that has it: the next bar, or else the one before it, or else what made the
/// change, if that is on this page.
fn after_trial(s: &AppState, trials: &[AtmosChangesRow], i: usize) -> String {
    if let Some(next) = trials.get(i + 1).or_else(|| trials[..i].last()) {
        return safe(&format!("trial-{}", next.id));
    }
    let trial = &trials[i];
    let told = pages::told(s, trial.into());
    let control = || match (Action::from_name(&trial.name), &trial.item) {
        (Some(action), Some(item)) => Some(match pages::controls_of(action) {
            // Its picker is called as its row.
            Some((_, table)) => format!("{} {item}-trigger", pages::list_key(table)),
            None => format!("{} {item} {}-trigger", pages::list_key(Metric::DisplaysConnected), told.what),
        }),
        (Some(_), None) => None,
        (None, _) if Metric::from_name(&trial.name)?.kind() == Kind::Choice => Some(format!("{}-trigger", trial.name)),
        (None, _) => Some(trial.name.clone()),
    };
    let of = if s.active_hub == told.hub { control() } else { None };
    of.map_or_else(|| page_key(s.active_hub), |key| safe(&key))
}

fn ask_to_keep(u: &Ui, trial: &AtmosChangesRow, now_ms: f64, first: bool) -> El {
    let p = u.p;
    let left = ((trial.until.unwrap_or_default() - now_ms) / 1000.0).ceil().clamp(0.0, 60.0);
    // Which of several displays it is, and how it was.
    let told = pages::told(u.s, trial.into());
    let own = Action::from_name(&trial.name).is_some_and(Action::sets_a_control);
    let what = match Metric::from_name(&trial.name) {
        Some(Metric::InputLeftHanded) => "Keep the mouse buttons like this?".into(),
        Some(Metric::FilmDirectScanout) => "Keep the new way to fill the screen?".into(),
        _ if own => "Keep the new display setting?".into(),
        _ => format!("Keep the new {}?", told.what.to_lowercase()),
    };
    let [change, heard] = [told.detail().to_string(), told.spoken()].map(|change| match own {
        true => format!("{} · {change}", told.what),
        false => change,
    });
    let work = u.s.metrics.turning(&trial.id);
    // The bar is there until atmosd says that the change is settled.
    let open = u.s.metrics.can_turn(trial);
    // Told in one piece, and without the seconds, or it would be told again with each of them.
    let mut alert = if heard.is_empty() { what.clone() } else { format!("{what} {heard}.") };
    alert += " It is undone automatically unless you keep it.";
    if let Some(Work::Failed(reason, _)) = work {
        alert = format!("{}. {alert}", bare(&sentence(reason)).trim_end_matches('.'));
    }
    let change = (!change.is_empty()).then_some(change);
    let about = if heard.is_empty() { told.what } else { heard };
    let failed = match work {
        Some(Work::Failed(reason, _)) => {
            // The bar takes its room from the page.
            let (key, reason) = (format!("trial {} failed", trial.id), sentence(reason));
            let words = prose(p, &reason).font(type_::HINT).color(p.danger).wrap().max_lines(2);
            Some(told_whole(u, words, &safe(&key), &bare(&reason), type_::HINT))
        }
        _ => None,
    };
    let choice = |key: &str, label: &str, weight: Weight, turn: Turn| {
        let trial = trial.clone();
        // All have room for the keys: with them "Keep" would come to where "Undo" just was.
        let (keys, ink, room) =
            if turn == Turn::Keep { ("Ctrl Enter", p.on_accent, 120.0) } else { ("Ctrl Z", p.text_raised, 128.0) };
        let shown = first && !u.narrow();
        let cap = shown.then(|| {
            text(keys).key("keys").transition(Transition::none()).font(type_::CAPTION).color(ink).a11y_hidden()
        });
        let button = button(p, key, label, weight, open).gap(space::S2).children(cap);
        let button = if u.narrow() { button } else { button.w(room) };
        if first { button.shortcut_hint(keys.replace(' ', "+")) } else { button }
            .label(format!("{label}: {about}"))
            // It keeps the focus while it waits.
            .focusable(true)
            .pressed(move |s: &mut AppState| {
                if open {
                    s.metrics.turn(turn, &trial);
                }
            })
    };
    // They come with the bar.
    let line = |words: String, key| text(words).key(key).transition(Transition::none()).a11y_hidden();
    let card = row()
        .key(safe(&format!("trial-{}", trial.id)))
        .w_full()
        .max_w(crate::ui::page::PAGE)
        .px(ROW_PAD)
        .py(space::S3)
        .gap(space::S3)
        .center_y()
        .radius(p.corner(radius::CARD))
        .fill(p.accent.alpha(0.14))
        .border(p.hair, p.edge(p.accent))
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .role("alert")
                .label(alert)
                .child(line(what, "what").font(type_::STRONG).color(p.t.text))
                .children(
                    change.map(|change| line(change, "change").font(type_::HINT).color(p.t.text).wrap().max_lines(3)),
                )
                .child(
                    line(format!("It is undone in {left:.0} second{}.", if left == 1.0 { "" } else { "s" }), "left")
                        .font(type_::HINT)
                        .color(p.t.text_secondary),
                )
                .children(failed.map(El::a11y_hidden)),
        )
        .child(choice("trial-undo", "Undo", Weight::Plain, Turn::Undo))
        .child(choice("trial-keep", "Keep", Weight::Strong, Turn::Keep));
    // As wide as the page, like [`gone`].
    col()
        .key(safe(&format!("row-{}", trial.id)))
        .transition(Transition::none())
        .w_full()
        .px(space::S6)
        .pb(space::S3)
        .items_center()
        .child(card)
}

//! The bars that ask whether to keep a change.

use rune::tok::space;
use rune::{El, Transition, col, row, text};

use crate::hub::Hub;
use crate::metrics::{Action, AtmosTrialsRow, DisplaysConnectedRow, Metric, Work};
use crate::state::{AppState, page_key};
use crate::theme::{radius, type_};
use crate::ui::kit::{Pressed, ROW_PAD, Ui, Weight, bare, button, prose, safe, sentence, told_whole};
use crate::ui::{LEAST, RAIL};
use crate::{arrange, pages};

/// Changes on trial, each with the time it has left. They are taken back when it runs out.
///
/// Like [`gone`], they show only where the page has made room.
pub fn trials(u: &Ui, now_ms: f64, hidden: f32) -> El {
    let trials = u.s.metrics.table::<AtmosTrialsRow>();
    // The keys answer the one that ends first.
    let after: Vec<_> = (0..trials.len()).map(|i| after_trial(u.s, &trials, i)).collect();
    let bars = trials.into_iter().zip(after).enumerate();
    let bars = bars.map(|(i, (trial, after))| ask_to_keep(u, trial, now_ms, i == 0).focus_return(after));
    let room = col().key("trials-room").clip_rounded(0.0).children(bars);
    // Nobody may miss what is undone unless they answer.
    if hidden > 0.0 { room.w(LEAST.0 - RAIL - u.p.hair - hidden).sticky_left(0.0) } else { room.w_full() }
}

/// Which menu of a display made this change.
fn menu_of(trial: &AtmosTrialsRow) -> Option<&'static str> {
    Some(match trial.name.split(' ').next()? {
        of if of == Action::DisplaysSetMode.name() => match trial.change.as_deref() {
            Some(change) if pages::is_of_rate(change) => "Refresh rate",
            _ => "Resolution",
        },
        of if of == Action::DisplaysSetScale.name() => "Scale",
        of if of == Action::DisplaysSetRotation.name() => "Rotation",
        _ => return None,
    })
}

/// What gets the focus when a bar goes that has it: the next bar, or else what made the change, if
/// that is on this page.
fn after_trial(s: &AppState, trials: &[AtmosTrialsRow], i: usize) -> String {
    let name = trials[i].name.as_str();
    if let Some(next) = trials.get(i + 1).or_else(|| trials[..i].last()) {
        return safe(&format!("trial-{}", next.name));
    }
    let of = name.split_once(' ').and_then(|(_, display)| {
        let pick = menu_of(&trials[i])?;
        let here = s.active_hub == Hub::Displays
            && s.metrics.table::<DisplaysConnectedRow>().iter().any(|d| d.on && d.name == display);
        here.then(|| safe(&format!("list {} {display} {pick}-trigger", Metric::DisplaysConnected.name())))
    });
    // Its picker is called as its row.
    let of = of.or_else(|| {
        let (action, id) = name.split_once(' ')?;
        let (hub, table) = Action::from_name(action).and_then(pages::controls_of)?;
        (s.active_hub == hub).then(|| safe(&format!("list {} {id}-trigger", table.name())))
    });
    let layout = Metric::InputLayout.name();
    let of = of.or_else(|| match name {
        _ if s.active_hub != Hub::Input => None,
        _ if name == layout => Some(format!("{layout}-trigger")),
        _ => (name == Metric::InputLeftHanded.name()).then(|| name.into()),
    });
    of.unwrap_or_else(|| page_key(s.active_hub))
}

fn ask_to_keep(u: &Ui, trial: AtmosTrialsRow, now_ms: f64, first: bool) -> El {
    let p = u.p;
    let left = ((trial.until - now_ms) / 1000.0).ceil().clamp(0.0, 60.0);
    let (what, about) = match trial.name.as_str() {
        name if name == Metric::InputLayout.name() => ("Keep the new keyboard layout?", "Keyboard layout"),
        name if name == Metric::InputLeftHanded.name() => ("Keep the mouse buttons like this?", "Mouse buttons"),
        name if name == Action::DisplaysArrange.name() => ("Keep the new arrangement?", "Displays"),
        name if name == Metric::FilmDirectScanout.name() => ("Keep the new way to fill the screen?", "Direct scanout"),
        name if name.split(' ').next().and_then(Action::from_name).is_some_and(Action::sets_a_control) => {
            ("Keep the new display setting?", "Display setting")
        }
        _ => match menu_of(&trial) {
            Some("Refresh rate") => ("Keep the new refresh rate?", "Refresh rate"),
            Some("Scale") => ("Keep the new scale?", "Scale"),
            Some("Rotation") => ("Keep the new rotation?", "Rotation"),
            _ => ("Keep the new resolution?", "Resolution"),
        },
    };
    let work = u.s.metrics.work(&format!("trial {}", trial.name));
    // The bar is there until atmosd says that the change is settled.
    let open = !matches!(work, Some(Work::Busy | Work::Done(_) | Work::Partly(_)));
    // Which of several displays it is, and how it was.
    let change = match trial.name.as_str() {
        name if name == Action::DisplaysArrange.name() => {
            let all = u.s.metrics.table::<DisplaysConnectedRow>();
            trial.change.as_deref().and_then(|change| arrange::told_change(change, &all))
        }
        name => trial.change.as_deref().map(|change| pages::told_of_display(name, change)),
    };
    let change = change.as_deref().filter(|change| !change.is_empty());
    // Told in one piece, and without the seconds, or it would be told again with each of them.
    let said = change.map_or(String::new(), |change| format!(" {}.", change.replace(" → ", " to ")));
    let mut told = format!("{what}{said} It is undone automatically unless you keep it.");
    if let Some(Work::Failed(reason)) = work {
        told = format!("{}. {told}", bare(&sentence(reason)).trim_end_matches('.'));
    }
    let failed = match work {
        Some(Work::Failed(reason)) => {
            // The bar takes its room from the page.
            let (key, reason) = (format!("trial {} failed", trial.name), sentence(reason));
            let words = prose(p, &reason).font(type_::HINT).color(p.danger).wrap().max_lines(2);
            Some(told_whole(u, words, &safe(&key), &bare(&reason), type_::HINT))
        }
        _ => None,
    };
    let (keep, undo) = (trial.name.clone(), trial.name.clone());
    let choice = |key: &str, label: &str, weight: Weight, name: String, keep: bool| {
        // All have room for the keys: with them "Keep" would come to where "Undo" just was.
        let (keys, ink, room) =
            if keep { ("Ctrl Enter", p.on_accent, 120.0) } else { ("Ctrl Z", p.text_raised, 128.0) };
        let shown = first && !u.narrow();
        let cap = shown.then(|| {
            text(keys).key("keys").transition(Transition::none()).font(type_::CAPTION).color(ink).a11y_hidden()
        });
        let button = button(p, key, label, weight, open).gap(space::S2).children(cap);
        let button = if u.narrow() { button } else { button.w(room) };
        if first { button.shortcut_hint(keys.replace(' ', "+")) } else { button }
            .label(format!("{label}: {}", change.unwrap_or(about).replace(" → ", " to ")))
            // It keeps the focus while it waits.
            .focusable(true)
            .pressed(move |s: &mut AppState| {
                if open {
                    s.metrics.settle_trial(&name, keep);
                }
            })
    };
    // They come with the bar.
    let line = |words: String, key| text(words).key(key).transition(Transition::none()).a11y_hidden();
    let card = row()
        .key(safe(&format!("trial-{}", trial.name)))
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
                .label(told)
                .child(line(what.into(), "what").font(type_::STRONG).color(p.t.text))
                .children(
                    change.map(|change| {
                        line(change.into(), "change").font(type_::HINT).color(p.t.text).wrap().max_lines(3)
                    }),
                )
                .child(
                    line(format!("It is undone in {left:.0} second{}.", if left == 1.0 { "" } else { "s" }), "left")
                        .font(type_::HINT)
                        .color(p.t.text_secondary),
                )
                .children(failed.map(El::a11y_hidden)),
        )
        .child(choice("trial-undo", "Undo", Weight::Plain, undo, false))
        .child(choice("trial-keep", "Keep", Weight::Strong, keep, true));
    // As wide as the page, like [`gone`].
    col()
        .key(safe(&format!("row-{}", trial.name)))
        .transition(Transition::none())
        .w_full()
        .px(space::S6)
        .pb(space::S3)
        .items_center()
        .child(card)
}

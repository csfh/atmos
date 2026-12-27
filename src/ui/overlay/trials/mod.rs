//! The bars that ask whether to keep a change.

mod after;
mod choices;

use atmos_protocol::view::Trial;
use rune::tok::space;
use rune::{El, Transition, col, row, text};

use crate::feed::Work;
use crate::state::safe;
use crate::theme::{radius, type_};
use crate::ui::kit::{ROW_PAD, Ui, bare, prose, told_whole};
use crate::ui::page::PAGE;
use crate::ui::{LEAST, RAIL};
use after::after;
use choices::choices;

/// Changes on trial, each with the time it has left. They are taken back when it runs out.
///
/// Like [`gone`](super::gone), they show only where the page has made room.
pub fn trials(u: &Ui, now_ms: f64, hidden: f32) -> El {
    let trials = &u.s.feed.frame().trials;
    // The keys answer the one that ends first.
    let bars = trials.iter().enumerate();
    let bars = bars.map(|(i, trial)| bar(u, trial, now_ms, i == 0).focus_return(after(u.s, trials, i)));
    let room = col().key("trials-room").clip_rounded(0.0).children(bars);
    // Nobody may miss what is undone unless they answer.
    if hidden > 0.0 { room.w(LEAST.0 - RAIL - u.p.hair - hidden).sticky_left(0.0) } else { room.w_full() }
}

/// The key of the bar of a change.
fn bar_key(trial: &Trial) -> String {
    safe(&format!("trial-{}", trial.id))
}

fn bar(u: &Ui, trial: &Trial, now_ms: f64, first: bool) -> El {
    let p = u.p;
    let failed = match u.s.feed.turning(trial) {
        Some(Work::Failed(why, _)) => Some(why.as_str()),
        _ => None,
    };
    let card = row()
        .key(bar_key(trial))
        .w_full()
        .max_w(PAGE)
        .px(ROW_PAD)
        .py(space::S3)
        .gap(space::S3)
        .center_y()
        .radius(p.corner(radius::CARD))
        .fill(p.accent.alpha(0.14))
        .border(p.hair, p.edge(p.accent))
        .child(labels(u, trial, now_ms, failed))
        .children(choices(u, trial, first));
    // As wide as the page, like [`gone`](super::gone).
    col()
        .key(safe(&format!("row-{}", trial.id)))
        .transition(Transition::none())
        .w_full()
        .px(space::S6)
        .pb(space::S3)
        .items_center()
        .child(card)
}

/// What is asked, what has changed, and how long there is to answer.
fn labels(u: &Ui, trial: &Trial, now_ms: f64, failed: Option<&str>) -> El {
    let p = u.p;
    let left = ((trial.until - now_ms) / 1000.0).ceil().clamp(0.0, 60.0);
    let left = format!("It is undone in {left:.0} second{}.", if left == 1.0 { "" } else { "s" });
    // They come with the bar.
    let line = |words: &str, key| text(words).key(key).transition(Transition::none()).a11y_hidden();
    let change = (!trial.change.is_empty())
        .then(|| line(&trial.change, "change").font(type_::HINT).color(p.t.text).wrap().max_lines(3));
    // The bar takes its room from the page.
    let failed_line = failed.map(|why| {
        let words = prose(p, why).font(type_::HINT).color(p.danger).wrap().max_lines(2);
        let key = safe(&format!("trial {} failed", trial.id));
        told_whole(u, words, &key, &bare(why), type_::HINT).a11y_hidden()
    });
    col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .role("alert")
        .label(told(trial, failed))
        .child(line(&trial.asks, "what").font(type_::STRONG).color(p.t.text))
        .children(change)
        .child(line(&left, "left").font(type_::HINT).color(p.t.text_secondary))
        .children(failed_line)
}

/// All of it in one piece, and without the seconds, or it would be told again with each of them.
fn told(trial: &Trial, failed: Option<&str>) -> String {
    let mut told = trial.asks.clone();
    if !trial.heard.is_empty() {
        told = format!("{told} {}.", trial.heard);
    }
    told += " It is undone automatically unless you keep it.";
    match failed {
        Some(why) => format!("{} {told}", bare(why)),
        None => told,
    }
}

//! What is said over every page while atmosd is gone.

use rune::tok::space;
use rune::{El, col, icon, row, text};

use crate::state::{AppState, page_key};
use crate::theme::{radius, type_};
use crate::ui::kit::{Pressed, ROW_PAD, Ui, Weight, bare, button, prose, told_whole};
use crate::ui::{icons, service};

/// Says that atmosd is gone, over every page: nothing on them can be relied on or changed.
///
/// The page below makes room for it, and it shows only where the page has: by itself it would come
/// and go right through the page's title.
pub fn gone(u: &Ui) -> El {
    col().key("gone-room").w_full().clip_rounded(0.0).children(alert(u))
}

fn alert(u: &Ui) -> Option<El> {
    let (s, p) = (u.s, u.p);
    let reason = s.metrics.lost().filter(|_| s.alone())?;
    let about =
        format!("{} Until {}, values may be outdated and changes fail.", service::why_lost(reason), service::until(s));
    let words = prose(p, &about).font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().max_lines(3);
    let words = told_whole(u, words, "gone about", &bare(&about), type_::HINT);
    let (does, can) = if s.metrics.updated() {
        (service::REOPEN, true)
    } else if s.metrics.restarting() {
        ("Restarting…", false)
    } else if s.metrics.retrying() {
        ("Trying…", false)
    } else if s.metrics.hangs() {
        ("Restart service", true)
    } else {
        ("Try again", true)
    };
    let again = button(p, "try-again", does, Weight::Plain, can)
        // It keeps the focus while it waits.
        .focusable(true)
        .pressed(|s: &mut AppState| {
            if s.metrics.updated() {
                return s.reopen();
            }
            if s.metrics.restarting() || s.metrics.retrying() {
                return;
            }
            if s.metrics.hangs() { s.restart_service() } else { s.start_service() }
        });
    let labels = col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        // Told in one piece, and not again as the button changes: see `toast`.
        .role("alert")
        .label(format!("{}. {}", service::LOST, bare(&about)))
        .child(text(service::LOST).key("title").font(type_::STRONG).color(p.t.text).a11y_hidden())
        .child(words.a11y_hidden());
    let alert = row()
        .key("gone")
        .focus_return(page_key(s.active_hub))
        .w_full()
        .max_w(crate::ui::page::PAGE)
        .px(ROW_PAD)
        .py(space::S3)
        .gap(space::S3)
        .radius(p.corner(radius::CARD))
        .fill(p.warn_dot.alpha(0.12))
        .border(p.hair, p.edge(p.warn_dot))
        .child(icon(&icons::ALERT, 16.0).key("icon").color(p.warn).mt(1.0).a11y_hidden())
        .child(labels)
        .child(again);
    Some(col().key("gone-row").w_full().px(space::S6).pt(space::S3).items_center().child(alert))
}

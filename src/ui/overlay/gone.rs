//! What is said over every page while atmosd is gone.

use rune::tok::space;
use rune::{El, col, icon, row, text};

use crate::state::{AppState, page_key};
use crate::theme::{radius, type_};
use crate::ui::kit::{Pressed, ROW_PAD, Ui, Weight, bare, button, prose, told_whole};
use crate::ui::page::PAGE;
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
    let lost = s.feed.lost().filter(|_| s.alone())?;
    let (why, until) = (service::why(lost), service::until(lost));
    let about = format!("{why} Until {until}, values may be outdated and changes fail.");
    let words = prose(p, &about).font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().max_lines(3);
    let words = told_whole(u, words, "gone about", &bare(&about), type_::HINT);
    // One that hangs is still there. It is restarted by the system, and reopening Atmos wouldn't help.
    let again = (!s.feed.hangs())
        .then(|| button(p, "gone-reopen", service::REOPEN, Weight::Plain, true).pressed_tx(AppState::reopen));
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
        .max_w(PAGE)
        .px(ROW_PAD)
        .py(space::S3)
        .gap(space::S3)
        .radius(p.corner(radius::CARD))
        .fill(p.warn_wash())
        .border(p.hair, p.edge(p.warn_dot))
        .child(icon(&icons::ALERT, 16.0).key("icon").color(p.warn).mt(1.0).a11y_hidden())
        .child(labels)
        .children(again);
    Some(col().key("gone-row").w_full().px(space::S6).pt(space::S3).items_center().child(alert))
}

//! How things went that were left under way, in the corner of the page.

use rune::tok::space;
use rune::{El, ScrollSpec, Spring, SpringPair, Transition, col, icon, row, text};

use crate::metrics::Action;
use crate::pages;
use crate::state::{AppState, STARRED, Toast, page_key};
use crate::theme::type_;
use crate::ui::kit::{Pressed, Ui, Weight, bare, button, floating, icon_button, prose, safe, sentence, told_whole};
use crate::ui::{LANDING, icons};

/// How things went that were left under way, in the corner of the page.
/// They are where they can be seen, also in a window with `hidden` of its width out of sight.
pub fn toasts(u: &Ui, hidden: f32) -> Option<El> {
    /// The height of a toast but for its lines, that of a line, and the most lines.
    const BARE: f32 = 43.0;
    const LINE: f32 = 16.0;
    const LINES: f32 = 3.0;
    let toasts = &u.s.toasts;
    // They stay on the page: where that is low, their texts are cut off sooner.
    let [w, h] = u.cx.layout_size("page-area").unwrap_or([f32::MAX; 2]);
    let wide = (w - hidden - 2.0 * space::S6).min(340.0);
    let (room, count) = (h - space::S6 - space::S2, toasts.len() as f32);
    let lines = ((room - (count - 1.0) * space::S2) / count - BARE) / LINE;
    (!toasts.is_empty()).then(|| {
        let shown = toasts.iter().map(|t| toast(u, t, wide, lines.clamp(1.0, LINES) as usize));
        let toasts = col()
            .key("toasts")
            .role("region")
            .label("Notifications")
            .pin(None, None, Some(space::S6 + hidden), Some(space::S6))
            .gap(space::S2)
            .on_hover_change(|s: &mut AppState, inside, _| s.toasts_held = inside)
            .children(shown);
        let toasts = if hidden > 0.0 { toasts.sticky_left(w - hidden - space::S6 - wide) } else { toasts };
        // Not even a line each: the latest are in view.
        if lines < 1.0 {
            return toasts.max_h(room.max(BARE + LINE)).scroll(ScrollSpec { stick_bottom: true });
        }
        toasts
    })
}

fn toast(u: &Ui, toast: &Toast, width: f32, lines: usize) -> El {
    const CLOSE: f32 = 24.0;
    let p = u.p;
    // What takes a settings file back has no row of its own. It is told as using it is.
    let back = toast.key.starts_with(Action::ProfilesRestore.name());
    let of = if back { Action::OmafileUse.name() } else { &toast.key };
    let about = pages::place_of(toast.hub, of).map_or(toast.hub.label(), |(name, _)| name);
    let (glyph, color) = if toast.failed { (&icons::ALERT, p.danger) } else { (&icons::CHECK, p.ok) };
    let (key, shown) = (toast.key.clone(), toast.clone());
    // Which page it was is known. That it was the wrong one may not have been.
    let undo = toast.key == STARRED;
    let does = if undo { "Undo" } else { "Show" };
    let here = toast.hub == u.s.active_hub && !undo;
    let key_of = |toast: &Toast| format!("toast {}", safe(&toast.key));
    let toast_key = key_of(toast);
    // Closed, it leaves the focus to the next one or the page. "Show" leaves it to what it opens.
    let all = &u.s.toasts;
    let at = all.iter().position(|other| other.key == toast.key).unwrap_or(0);
    let next = all.get(at + 1).or_else(|| all[..at].last());
    let after = next.map_or_else(|| page_key(u.s.active_hub), key_of);
    let said = if toast.failed { sentence(&toast.text) } else { toast.text.clone() };
    let words = prose(p, &said).font(type_::HINT).color(p.t.text_secondary).wrap().max_lines(lines);
    let said = bare(&said);
    let words = told_whole(u, words, &format!("{toast_key} text"), &said, type_::HINT);
    // The buttons are on the line of the title. What it says has all of the width below them.
    let show = if here { 0.0 } else { rune::text::advance(does, type_::LABEL).ceil() + 2.0 * space::S2 + space::S1 };
    let taken = show + CLOSE + space::S2;
    let labels = col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        // Everything inside an announcement is announced too, each part by itself. So it is told
        // here in one piece, and the buttons stay outside.
        .role(if toast.failed { "alert" } else { "status" })
        .label(format!("{about}: {said}"))
        .child(text(about).key("about").font(type_::STRONG).color(p.t.text).truncate().mr(taken).a11y_hidden())
        .child(words.a11y_hidden());
    let close = icon_button(p, "toast-close", &icons::CLOSE, &format!("Close: {about}"), CLOSE)
        .focus_return(after.clone())
        .pressed(move |s: &mut AppState| s.toasts.retain(|toast| toast.key != key));
    let show = (!here).then(|| {
        let button = button(p, if undo { "toast-undo" } else { "toast-show" }, does, Weight::Quiet, true);
        let button = button.label(format!("{does}: {about}")).h(CLOSE);
        match undo {
            true => button.focus_return(after).pressed(move |s: &mut AppState| s.unstar_from_afar(shown.hub)),
            false => button.pressed(move |s: &mut AppState| s.follow(&shown)),
        }
    });
    // Level with the title, which is not as high as they are.
    let buttons = row().key("buttons").pin(None, Some(space::S2), Some(space::S2), None).gap(space::S1);
    let buttons = buttons.children(show).child(close);
    // Up from the edge it sits at, and out the same way.
    let springs = SpringPair::new(Spring::new(0.24, 0.0), Spring::new(0.16, 0.0));
    let rise = Transition::offset(0.0, space::S6).combined(Transition::opacity()).springs(springs);
    let card = row()
        .key(toast_key)
        .w(width)
        .padding(space::S3)
        .gap(space::S3)
        .items_start()
        .fill(p.menu)
        .transition(rise)
        .instant_changes()
        .focus_return(LANDING)
        .child(icon(glyph, 16.0).key("glyph").color(color).a11y_hidden())
        .child(labels)
        .child(buttons);
    floating(p, card)
}

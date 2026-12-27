//! How things went that were left under way, in the corner of the page.

use rune::tok::space;
use rune::{El, ScrollSpec, Spring, SpringPair, Transition, col, icon, row, text};

use crate::state::{AppState, Toast, page_key, safe};
use crate::theme::type_;
use crate::ui::kit::{Pressed, Ui, Weight, bare, button, floating, icon_button, prose, told_whole};
use crate::ui::{LANDING, icons};

/// How high the button is that closes a toast, and how wide.
const CLOSE: f32 = 24.0;

/// They are where they can be seen, also in a window with `hidden` of its width out of sight.
pub fn toasts(u: &Ui, hidden: f32) -> Option<El> {
    /// The height of a toast but for its lines, that of a line, and the most lines.
    const BARE: f32 = 43.0;
    const LINE: f32 = 16.0;
    const LINES: f32 = 3.0;
    let toasts = &u.s.toasts.all;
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
            .on_hover_change(|s: &mut AppState, inside, _| s.toasts.held = inside)
            .children(shown);
        let toasts = if hidden > 0.0 { toasts.sticky_left(w - hidden - space::S6 - wide) } else { toasts };
        // Not even a line each: the latest are in view.
        if lines < 1.0 {
            return toasts.max_h(room.max(BARE + LINE)).scroll(ScrollSpec { stick_bottom: true });
        }
        toasts
    })
}

fn key_of(toast: &Toast) -> String {
    format!("toast {}", safe(&toast.key))
}

fn toast(u: &Ui, toast: &Toast, width: f32, lines: usize) -> El {
    let p = u.p;
    let (glyph, color) = if toast.failed { (&icons::ALERT, p.danger) } else { (&icons::CHECK, p.ok) };
    // The buttons are on the line of the title. What it says has all of the width below them.
    let more = more(u, toast);
    let shown = |(_, does): &(El, &str)| rune::text::advance(does, type_::LABEL).ceil() + 2.0 * space::S2 + space::S1;
    let taken = more.as_ref().map_or(0.0, shown) + CLOSE + space::S2;
    // Level with the title, which is not as high as they are.
    let buttons = row().key("buttons").pin(None, Some(space::S2), Some(space::S2), None).gap(space::S1);
    let buttons = buttons.children(more.map(|(button, _)| button)).child(close(u, toast));
    // Up from the edge it sits at, and out the same way.
    let springs = SpringPair::new(Spring::new(0.24, 0.0), Spring::new(0.16, 0.0));
    let rise = Transition::offset(0.0, space::S6).combined(Transition::opacity()).springs(springs);
    let card = row()
        .key(key_of(toast))
        .w(width)
        .padding(space::S3)
        .gap(space::S3)
        .items_start()
        .fill(p.menu)
        .transition(rise)
        .instant_changes()
        .focus_return(LANDING)
        .child(icon(glyph, 16.0).key("glyph").color(color).a11y_hidden())
        .child(labels(u, toast, taken, lines))
        .child(buttons);
    floating(p, card)
}

/// What it is about and what it says. The buttons have `taken` this much from the first line.
fn labels(u: &Ui, toast: &Toast, taken: f32, lines: usize) -> El {
    let (p, said) = (u.p, bare(&toast.text));
    let words = prose(p, &toast.text).font(type_::HINT).color(p.t.text_secondary).wrap().max_lines(lines);
    let words = told_whole(u, words, &format!("{} text", key_of(toast)), &said, type_::HINT);
    col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        // Everything inside an announcement is announced too, each part by itself. So it is told
        // here in one piece, and the buttons stay outside.
        .role(if toast.failed { "alert" } else { "status" })
        .label(format!("{}: {said}", toast.of))
        .child(
            text(toast.of.as_str()).key("about").font(type_::STRONG).color(p.t.text).truncate().mr(taken).a11y_hidden(),
        )
        .child(words.a11y_hidden())
}

/// The button that takes it back, or shows what it is about on another page, and what it says.
fn more(u: &Ui, toast: &Toast) -> Option<(El, &'static str)> {
    let (own, undo) = (toast.clone(), toast.back.is_some());
    let does = if undo { "Undo" } else { "Show" };
    let quiet = |key| button(u.p, key, does, Weight::Quiet, true).label(format!("{does}: {}", toast.of)).h(CLOSE);
    let button = match undo {
        true => quiet("toast-undo").focus_return(after(u, toast)).pressed(move |s: &mut AppState| s.undo_told(&own)),
        // It leaves the focus to what it opens.
        false if toast.page() != u.s.active_hub => quiet("toast-show").pressed(move |s: &mut AppState| s.follow(&own)),
        false => return None,
    };
    Some((button, does))
}

fn close(u: &Ui, toast: &Toast) -> El {
    let key = toast.key.clone();
    icon_button(u.p, "toast-close", &icons::CLOSE, &format!("Close: {}", toast.of), CLOSE)
        .focus_return(after(u, toast))
        .pressed(move |s: &mut AppState| s.toasts.all.retain(|toast| toast.key != key))
}

/// What has the focus once a toast is closed: the next one, or the page.
fn after(u: &Ui, toast: &Toast) -> String {
    let all = &u.s.toasts.all;
    let at = all.iter().position(|other| other.key == toast.key).unwrap_or(0);
    all.get(at + 1).or_else(|| all[..at].last()).map_or_else(|| page_key(u.s.active_hub), key_of)
}

//! The rows of a card: a name, what there is to say about it, and a control or a value.

mod copying;
mod notes;
mod progress;
#[cfg(test)]
mod tests;
mod values;
mod within;

use rune::tok::space;
use rune::{Curve, El, Transition, col, el, row, text};

pub(crate) use copying::copy_hidden;
pub use copying::{COPY_EDGE, copied_row, copy_button};
pub use notes::{NOTE_PAD, good_row, note_row};
pub use progress::Progress;
pub use values::{absent_row, list_row, typed_value, value_box, value_row, value_text, value_width, value_within};
pub use within::{change_within, code_within, folder_within, parts_within, passage, path_within};

use super::buttons::{switchable, toggle_switch};
use super::tips::{told_beyond, told_whole};
use super::words::{marked, one_line, prose, prose_within, together};
use super::{ROW_PAD, Ui, name_beside, skeleton_line, working};
use crate::state::AppState;
use crate::theme::{Paint, radius, type_};
use values::value_font;

/// A label, a line under it, and a control at the trailing edge. The line is the hint, if there is
/// one, until there is something to say about the last change.
pub fn setting_row(p: Paint, key: &str, label: &str, hint: &str, progress: &Progress, control: El) -> El {
    named_row(p, key, (label, NAME), hint, progress, control)
}

/// [`setting_row`] for words that can be cut off, such as a path. Its name stays on one line.
pub fn words_row(p: Paint, key: &str, label: &str, hint: &str, progress: &Progress, control: El) -> El {
    let whole = rune::text::advance(label, type_::STRONG).ceil().clamp(NAME, ON_ONE_LINE);
    named_row(p, key, (label, whole), hint, progress, control)
}

/// A row for a folder, whose path is below its name: beside two buttons it would have no room. It has none
/// while it is read.
pub fn folder_row(u: &Ui, key: &str, label: &str, path: Option<&str>, progress: &Progress, control: El) -> El {
    let below = match path {
        Some(path) => value_text(u, key, (path, ""), true, ""),
        None => skeleton_line(u.p, "reading", value_font("/"), 128.0),
    };
    let name = text(together(label)).key("label").wrap();
    row_with(u.p, key, (name, NAME), Some(row().key("path").child(below)), progress, control)
}

fn named_row(p: Paint, key: &str, (label, keeps): (&str, f32), hint: &str, progress: &Progress, control: El) -> El {
    let hint_line = progress.line.map_or_else(|| prose(p, hint), |room| prose_within(p, hint, room));
    let hint_line = hint_line.key("hint").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    // Its name is one of ours, and never so long that it has to be cut off.
    let name = text(together(label)).key("label").wrap();
    row_with(p, key, (name, keeps), (!hint.is_empty()).then_some(hint_line), progress, control)
}

/// A setting row that is a switch as a whole. It says its name and hint itself, so what is written
/// in it isn't read once more.
pub fn switch_row(
    u: &Ui,
    key: &str,
    label: &str,
    hint: &str,
    progress: &Progress,
    on: bool,
    flip: impl Fn(&mut AppState) + 'static,
) -> El {
    let p = u.p;
    let hint_line = prose(p, hint).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    let name = text(together(label)).key("label").wrap().a11y_hidden();
    let hint_line = (!hint.is_empty()).then(|| hint_line.a11y_hidden());
    let row = row_with(p, key, (name, NAME), hint_line, progress, u.fades(toggle_switch(p, key, on)));
    let row = switchable(row, p, label, on, flip).description(progress.about(hint));
    u.served(key, row)
}

/// A setting row for an item of a list. Its detail comes from the machine and can be endless, so
/// it stays on one line.
/// `shown` is as much of the detail as there is room for: see [`parts_within`], [`change_within`] and [`passage`].
/// `code` is the part of the detail that is a command, if any. Where that is all of it, only its letters tell.
/// `icon` is [`ICON`] large, and `query` is what the list is searched for. A row that is `whole` is one control,
/// which says itself what is written in it.
pub fn item_row(
    u: &Ui,
    key: &str,
    icon: Option<El>,
    (label, detail, shown, code): (&str, &str, &str, &str),
    query: &str,
    progress: &Progress,
    (control, whole): (El, bool),
) -> El {
    let p = u.p;
    let silent = |e: El| if whole { e.a11y_hidden() } else { e };
    let font = if !code.is_empty() && code == detail { type_::CODE } else { type_::HINT };
    // In a search, what was found is what to see.
    let line = if code.is_empty() || code == detail || !query.is_empty() {
        marked(p, shown, query, 1)
    } else if let Some(before) = shown.strip_suffix(code) {
        // As where it is all there is.
        let span = rune::Span::new(before.len(), shown.len()).mono().size(type_::CODE.size);
        text(shown).spans(vec![span])
    } else {
        prose(p, &shown.replace(code, &format!("`{code}`")))
    };
    let line = one_line(line.font(font).color(p.t.text_secondary), shown);
    let line = if shown == detail { line } else { line.label(detail) };
    let line = told_beyond(u, line, &format!("{key} hint"), (detail, shown), font);
    let name =
        told_whole(u, one_line(marked(p, label, query, 1), label), &format!("{key} label"), label, type_::STRONG);
    // A short name leaves its room to the value. While something is done, it has more to say.
    let words = |words, font| rune::text::advance(words, font).ceil() + 1.0;
    let all = words(label, type_::STRONG).max(words(detail, font));
    let keeps = if progress.now.is_some() { NAME } else { all.min(NAME) };
    led_row(p, key, icon, (silent(name), keeps), (!detail.is_empty()).then(|| silent(line)), progress, control)
}

/// A row for something that is wrong, with the reason under its name. That is all there is to know,
/// so it is never cut off. `query` is what the list is searched for.
pub fn problem_row(
    p: Paint,
    key: &str,
    icon: Option<El>,
    (label, reason): (&str, &str),
    query: &str,
    progress: &Progress,
    control: El,
) -> El {
    let line = marked(p, reason, query, 1).key("reason").font(type_::HINT).color(p.danger).wrap_anywhere();
    let name = marked(p, label, query, 1).key("label").wrap_anywhere();
    led_row(p, key, icon, (name, NAME), (!reason.is_empty()).then_some(line), progress, control)
}

/// How high a row is, with and without a line under its name.
pub const TALL_ROW: f32 = 56.0;
pub const LOW_ROW: f32 = 44.0;

/// How high a [`setting_row`] is that says all of this beside a control this wide, on a page this wide.
pub fn explained_height(page: f32, label: &str, hint: &str, control: f32) -> f32 {
    let room = name_beside(page, control).max(NAME);
    let anywhere = rune::text::RichLayoutOptions::new().wrap_anywhere();
    let high = |words: &str, font| rune::text::measure_with(&together(words), &[], font, Some(room), anywhere).1;
    let name = high(label, type_::STRONG);
    if hint.is_empty() {
        return LOW_ROW.max(name + 2.0 * LOW_PAD);
    }
    TALL_ROW.max(name + LABEL_GAP + high(hint, type_::HINT) + 2.0 * space::S2)
}

/// Above and below a name alone, and between a name and the line under it.
const LOW_PAD: f32 = 3.0;
const LABEL_GAP: f32 = 2.0;

/// What a name keeps of its row at least, unless it is shorter, however long the value beside it
/// is. The value is cut off first.
pub const NAME: f32 = 120.0;

/// What a name keeps at most to stay on one line, so that a narrow window has room for its value too.
const ON_ONE_LINE: f32 = 156.0;

/// `keeps` is how much of the row stays with its name and hint, however long the value.
fn row_with(p: Paint, key: &str, name: (El, f32), hint: Option<El>, progress: &Progress, control: El) -> El {
    led_row(p, key, None, name, hint, progress, control)
}

/// The icon of a list row, and how far its name is from it.
pub const ICON: f32 = 28.0;
pub const ICON_GAP: f32 = space::S3;

/// [`row_with`] an icon at its leading edge.
fn led_row(
    p: Paint,
    key: &str,
    icon: Option<El>,
    (name, keeps): (El, f32),
    hint: Option<El>,
    progress: &Progress,
    control: El,
) -> El {
    // The gap of the row is for what is at its other end.
    let icon = icon.map(|icon| icon.mr(ICON_GAP - space::S6));
    // Name and hint come with their row, and don't fade in once more by themselves.
    let mut title = row().key("title").gap(6.0).center_y().w_full().transition(Transition::none());
    title = title.child(name.font(type_::STRONG).color(p.t.text).shrink().min_w(0.0).transition(Transition::none()));
    if progress.busy() && progress.says.is_none() {
        title = title.child(working(p, "Working…", type_::CAPTION));
    }
    let (mut outcome, mut under) = (progress.line(p, key), None);
    let below = progress.below();
    if below.is_some() {
        under = outcome.take().map(|line| line.w_full());
    }
    // Nothing below the row may move when the outcome comes. It lies over the hint, which keeps
    // its place. Without a hint, the row is just high enough for both lines.
    let (height, pad) = if hint.is_some() { (TALL_ROW, space::S2) } else { (LOW_ROW, LOW_PAD) };
    let labels = col().key("labels").grow(1.0).min_w(keeps).gap(LABEL_GAP).transition(Transition::none()).child(title);
    // They have what a value leaves them, which is another width with every other reading. Nobody sees how they
    // get there, and the window would draw half a second for it.
    let labels = if progress.changes { labels } else { labels.instant_changes() };
    let labels = match hint {
        Some(hint) => {
            let hint = hint.grid_cell(0).min_w(0.0).transition(Transition::none());
            // The hint makes way for it at once too, and fades in again.
            let hint = match outcome {
                Some(_) => hint.opacity(0.0).opacity_motion(Curve::Instant).a11y_hidden(),
                None => hint,
            };
            let outcome = outcome.map(|line| line.grid_cell(0).min_w(0.0));
            let about = el().key("about").transition(Transition::none());
            labels.child(about.w_full().equal_columns(1).child(hint).children(outcome))
        }
        None => labels.children(outcome),
    };
    let row =
        row().key(key).w_full().min_h(height).px(ROW_PAD).gap(space::S6).center_y().radius(p.corner(radius::CONTROL));
    // The control stays the same element, or it would lose the focus when a change fails.
    let taken = if icon.is_some() { ICON + ICON_GAP } else { 0.0 };
    let row = row.children(icon);
    match below {
        Some(room) => row
            .flex_wrap()
            .gaps(space::S1, space::S6)
            .py(space::S2)
            .child(labels.w(keeps))
            .child(control.max_w(room - taken - (keeps - NAME).max(0.0)))
            .children(under),
        None => row.py(pad).child(labels).child(control),
    }
}

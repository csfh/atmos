//! Rows that show a value.

use atmos_protocol::view::Meter;
use rune::tok::{TextStyle, space};
use rune::{El, Side, el, row, text};

use super::copying::{COPY_EDGE, copy_button};
use super::progress::Progress;
use super::{NAME, row_with, words_row};
use crate::theme::{radius, type_};
use crate::ui::kit::editing::{copied_value, copyable};
use crate::ui::kit::marks::marked;
use crate::ui::kit::meters::meter;
use crate::ui::kit::tips::{TIP_DELAY, tipped, told_beyond};
use crate::ui::kit::words::{one_line, together};
use crate::ui::kit::{Ui, skeleton_line};

/// Monospaced for addresses, paths and commands, also several of them. All else is in the letters of the page:
/// amounts, states, names, and versions, which only look alike if none of them is guessed at.
pub(super) fn value_font(value: &str) -> TextStyle {
    let code = |word: &str| {
        // What is left of a path is still one: see `path_within`.
        let word = word.trim_start_matches('…');
        let host = word.split('/').next().unwrap_or(word);
        let address = host.parse::<std::net::Ipv4Addr>().is_ok() || word.contains(':');
        word.starts_with(['~', '/']) || word.starts_with("ssh ") || !word.contains(' ') && address
    };
    // Digits of one width come with a dash as wide, which pulls a date or a version apart.
    let dashed = value.split('-').skip(1).zip(value.split('-')).any(|(after, before)| {
        before.ends_with(|c: char| c.is_ascii_digit()) && after.starts_with(|c: char| c.is_ascii_digit())
    });
    match () {
        () if value.split(", ").all(code) => type_::CODE,
        () if dashed => type_::HINT,
        () => type_::VALUE,
    }
}

/// How wide [`value_text`] is where there is room for all of it.
pub fn value_width(value: &str, sure: bool) -> f32 {
    rune::text::advance(value, if sure { value_font(value) } else { type_::HINT }).ceil()
}

/// The reading of the row with this key, beside its name. Long ones end in an
/// ellipsis and show in full on hover. `sure` is false for what is only words, such as a remark in its
/// place or a version.
/// `query` is what the list that it is in is searched for. What is `exact` is told in any case.
pub fn value_text(u: &Ui, key: &str, (value, exact): (&str, &str), sure: bool, query: &str) -> El {
    value_within(u, key, (value, value, exact), sure, None, query)
}

/// [`value_text`] of which only `shown` is there: see [`path_within`]. What is `newer` of a version stands out, as
/// package managers show how much of it an update changes.
pub fn value_within(
    u: &Ui,
    key: &str,
    (whole, value, exact): (&str, &str, &str),
    sure: bool,
    newer: Option<usize>,
    query: &str,
) -> El {
    let p = u.p;
    let font = if sure { value_font(whole) } else { type_::HINT };
    let words = match newer.filter(|_| query.trim().is_empty()) {
        Some(from) => text(value).spans(vec![rune::Span::new(from, value.len()).color(p.t.text)]),
        None => marked(p, value, query, 1),
    };
    let words = one_line(words.font(font).color(p.t.text_secondary).shrink(), value);
    let key = format!("{key} value");
    if exact.is_empty() {
        let words = if value == whole { words } else { words.label(whole) };
        return told_beyond(u, words, &key, (whole, value), font);
    }
    tipped(u, words.key(key.clone()), &key, exact, (Side::Top, TIP_DELAY)).description(exact)
}

/// What a value stands in, at the end of a row. It has its size and place at once: a reading that is longer
/// than the last one would stick out of a box that takes its time, and twitch. The same goes for a box around
/// it, whose size depends on it.
pub fn value_box(value: El) -> El {
    row().key("value-box").min_w(0.0).shrink().justify_end().child(value).instant_changes()
}

/// The value of a slider, which can be pressed to type another one. The words end where those of
/// other rows do, and the room around them shows under the pointer.
pub fn typed_value(u: &Ui, key: &str, value: &str) -> El {
    let p = u.p;
    let own = format!("{key} type");
    let words = text(value).key("words").font(value_font(value)).color(p.t.text_secondary);
    let place = row()
        .key(own.clone())
        .h(24.0)
        .min_w(24.0)
        .justify_end()
        .px(6.0)
        .mr(-6.0)
        .center_y()
        .radius(p.corner(radius::CONTROL));
    let place = place.hover(p.t.hover).press(p.t.press).child(words);
    tipped(u, place, &own, "Type a value", (Side::Top, TIP_DELAY))
}

/// A row for what isn't there, which says why: beside the name if that is short, or else below it,
/// where it can wrap. A reason that is cut off is none.
pub fn absent_row(u: &Ui, key: &str, label: &str, why: &str) -> El {
    // What the narrowest window has beside the room that a name keeps.
    const BESIDE: f32 = 190.0;
    // A sentence below the name, and only words beside it.
    let value = why.strip_suffix('.').unwrap_or(why);
    if rune::text::advance(value, type_::VALUE) <= BESIDE {
        return value_row(u, key, label, "", (value, false), None);
    }
    let p = u.p;
    let line = text(together(why)).font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    let why = copyable(p, &format!("{key} why"), why, line);
    let name = text(together(label)).key("label").wrap();
    row_with(p, key, (name, NAME), Some(why), &Progress::default(), el().key("none"))
}

/// A row with a value, and how full that is, if it is a level. A value that isn't `sure` is only words.
pub fn value_row(u: &Ui, key: &str, label: &str, hint: &str, (value, sure): (&str, bool), of: Option<&Meter>) -> El {
    let words = copyable(u.p, &format!("{key} value"), value, value_text(u, key, (value, ""), sure, ""));
    let words = value_box(words).max_w(380.0);
    let words = match of.zip(u.level_width(0.0)) {
        Some((of, width)) => {
            let bar = row().key("level-box").w(width).child(meter(u, of));
            let control = row().key("control").gap(space::S2).center_y().shrink().min_w(0.0).instant_changes();
            control.child(words).child(bar)
        }
        None => words,
    };
    let row = words_row(u.p, key, label, hint, &Progress::default(), words);
    if sure { copied_value(u, key, "Copy value", value, row) } else { row }
}

/// What the button that copies a list takes beside it, with the gap.
const BESIDE_LIST: f32 = 44.0;

/// A row for several values, such as addresses, which are too long for the room beside the name.
/// They are below it, where all can be read. None while they are being read, which takes the same room. `copying` is
/// what copying them is called, if they are of use elsewhere.
pub fn list_row(u: &Ui, key: &str, label: &str, values: Option<&str>, copying: &str) -> El {
    let p = u.p;
    let name = text(together(label)).key("label").wrap();
    let (below, button) = match values {
        Some(values) => {
            // Addresses are in letters of one width, as elsewhere, where that takes no second line: the row
            // must not grow as they come in.
            let fits = rune::text::advance(values, type_::CODE) <= u.name_beside(BESIDE_LIST);
            let font = if fits && value_font(values) == type_::CODE { type_::CODE } else { type_::HINT };
            let words = text(values).font(font).color(p.t.text_secondary).wrap_anywhere();
            let button = copy_button(u, key, [copying, &format!("{label} copied")], "", (values, false));
            (copyable(p, &format!("{key} value"), values, words), Some(button.mr(COPY_EDGE)))
        }
        None => (skeleton_line(p, "reading", type_::HINT, 168.0), None),
    };
    let button = button.filter(|_| !copying.is_empty()).unwrap_or_else(|| el().key("none"));
    let row = row_with(p, key, (name, NAME), Some(below), &Progress::default(), button);
    copied_value(u, key, "Copy value", values.unwrap_or_default(), row)
}

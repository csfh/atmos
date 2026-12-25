//! The rows of a card: a name, what there is to say about it, and a control or a value.

use std::borrow::Cow;
use std::time::Duration;

use rune::tok::{TextStyle, space};
use rune::{Curve, El, Side, Transition, Tx, col, el, icon, row, text};

use super::buttons::{Pressed, switchable, toggle_switch};
use super::editing::{copied_value, copyable};
use super::readings::charge_meter;
use super::surfaces::gives_way;
use super::tips::{TIP_DELAY, tipped, told_beyond, told_whole};
use super::words::{
    bare, marked, mid_sentence, news, one_line, prose, prose_to_copy, prose_within, sentence, together,
};
use super::{ROW_PAD, Ringed, Ui, skeleton_line, working};
use crate::metrics::{Action, Metric, Work};
use crate::state::AppState;
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;

/// How a change is going, and where a row is told. The default is for a row that only shows something.
#[derive(Default)]
pub struct Progress<'a> {
    /// Whether the row can be changed at all.
    changes: bool,
    now: Option<&'a Work>,
    /// How it went, once the focus has moved on: see [`AppState::known`].
    known: Option<&'a Work>,
    /// What to do meanwhile, if that is more than wait.
    says: Option<&'static str>,
    /// What a control may take of a row on a narrow page.
    room: Option<f32>,
    /// How wide the line under the name is, where that is narrow.
    line: Option<f32>,
}

impl<'a> Progress<'a> {
    /// Of a row whose control is this wide, which leaves its hint little room on a narrow page. The lines
    /// of the hint are about equally long then.
    pub fn beside(self, u: &Ui, taken: f32) -> Progress<'a> {
        Progress { line: u.narrow().then(|| u.name_beside(taken)), ..self }
    }

    /// Of all changes with these keys.
    pub fn of(u: &Ui<'a>, keys: impl IntoIterator<Item = impl AsRef<str>>) -> Progress<'a> {
        let s = u.s;
        let mut progress =
            Progress { changes: true, room: u.narrow().then(|| u.left_beside(0.0)), ..Progress::default() };
        for key in keys {
            let (now, known) = (s.metrics.work(key.as_ref()), s.known.get(key.as_ref()));
            progress.now = progress.now.filter(|now| **now == Work::Busy).or(now).or(progress.now);
            progress.known = known.or(progress.known);
            if key.as_ref() == Action::AudioTestMicrophone.name() {
                progress.says = s.listening.map(|(_, plays)| if plays { "Playing it back…" } else { "Speak now…" });
            }
        }
        progress
    }

    pub fn busy(&self) -> bool {
        matches!(self.now, Some(Work::Busy))
    }

    /// What a screen reader adds to the name of a row's control: how its last change went, or
    /// else the hint. Both stand beside the control, where the focus doesn't come.
    pub fn about(&self, hint: &str) -> String {
        match self.known {
            Some(Work::Failed(reason)) => bare(&sentence(reason)),
            Some(Work::Partly(said)) => bare(said),
            Some(Work::Done(said)) if !said.is_empty() => bare(said),
            _ => bare(hint),
        }
    }

    /// What a control may take of the row, if why it failed is too much to say beside one: on a narrow
    /// page that would be a pillar of a word or two a line. It goes below both then.
    fn below(&self) -> Option<f32> {
        // Two lines beside a slider.
        const BESIDE: f32 = 270.0;
        let Some(Work::Failed(reason) | Work::Partly(reason)) = self.now else { return None };
        self.room.filter(|_| rune::text::advance(&bare(&sentence(reason)), type_::HINT) > BESIDE)
    }

    /// What to say in place of a row's hint.
    fn line(&self, p: Paint, key: &str) -> Option<El> {
        let (said, color) = match self.now? {
            Work::Busy => (self.says?.to_string(), p.accent_text),
            Work::Failed(reason) => (sentence(reason), p.danger),
            Work::Partly(said) => (said.clone(), p.warn),
            Work::Done(said) if !said.is_empty() => (said.clone(), p.ok),
            _ => return None,
        };
        let line = prose_to_copy(&said).font(type_::HINT).color(color).wrap_anywhere();
        // To look an error up, or send it to somebody.
        let line = copyable(p, &format!("{key} outcome"), &bare(&said), line);
        Some(line.live_region(rune::LiveRegion::Polite).transition(gives_way()))
    }
}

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

/// As many of the parts of a detail as fit in this room, from the first, which is always there. A part
/// that is cut off says less than nothing. Of a path at the end, as much as fits is shown from its end, if that
/// is more than the name of the file. A sentence there, or all by itself, says something without its end too.
pub fn parts_within(detail: &str, room: f32) -> Cow<'_, str> {
    let fits = |words: &str| rune::text::advance(words, type_::HINT) <= room;
    let is_path = |words: &str| words.starts_with('/') || words.starts_with("~/");
    let mut shown = detail;
    while !fits(shown) {
        let Some((before, last)) = shown.rsplit_once(" · ") else {
            if is_path(shown) {
                return path_within(shown, room, type_::HINT);
            }
            return sentence_within("", shown, fits).map_or(shown.into(), Cow::Owned);
        };
        if is_path(last) {
            let folders = last.match_indices('/').skip(1).map(|(at, _)| &last[at..]);
            let mut ends = folders.filter(|end| end[1..].contains('/')).map(|end| format!("{before} · …{end}"));
            if let Some(short) = ends.find(|words| fits(words)) {
                return short.into();
            }
        } else if let Some(short) = sentence_within(&shown[..shown.len() - last.len()], last, fits) {
            return short.into();
        }
        shown = before;
    }
    shown.into()
}

/// More letters than this in a name are a lot of room to leave empty.
const LONG_NAME: usize = 12;

/// Whether this is what something is called, such as a file, a variable or what is quoted, and no word of a language.
fn is_a_name(word: &str) -> bool {
    let within = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '“');
    within.contains(['/', '_', ':', '.', '“']) || within.contains(|c: char| c.is_ascii_digit())
}

/// `before`, which ends as it is to be, and as many whole words of `last` as fit, if that is a sentence and
/// enough of it is left to say what it is about. A long name that comes next is what tells it from others, and is
/// there as far as there is room.
fn sentence_within(before: &str, last: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    // By itself it needs less, as there is nothing else to show instead.
    let (long, least) = if before.is_empty() { (2, 2) } else { (4, 3) };
    let ends: Vec<usize> = last.match_indices(' ').map(|(at, _)| at).collect();
    if ends.len() < long {
        return None;
    }
    // Neither a comma nor an open bracket before the ellipsis.
    let short = |at: usize| {
        let words = last[..at].trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')');
        format!("{before}{words}…")
    };
    let words = ends.partition_point(|at| fits(&short(*at)));
    let next = if words == 0 { 0 } else { ends[words - 1] + 1 };
    let name = &last[next..ends.get(words).copied().unwrap_or(last.len())];
    if name.chars().count() > LONG_NAME && is_a_name(name) {
        let cuts: Vec<usize> = name.char_indices().map(|(at, _)| next + at).collect();
        let letters = cuts.partition_point(|at| fits(&short(*at)));
        if letters > LONG_NAME / 2 {
            return Some(short(cuts[letters - 1]));
        }
    }
    (words >= least).then(|| short(ends[words - 1]))
}

/// A path in this room. The folders that it is in give way first, one after another, as most begin alike. All else
/// stays as it is, and so does one whose file name alone is too long.
pub fn path_within(path: &str, room: f32, font: TextStyle) -> Cow<'_, str> {
    let fits = |words: &str| rune::text::advance(words, font) <= room;
    let is_path = path.starts_with('/') || path.starts_with("~/");
    // Several are parted by colons, and what has a space may be a command.
    if !is_path || path.contains([' ', ':']) || fits(path) {
        return path.into();
    }
    let ends = path.match_indices('/').skip(1).map(|(at, _)| &path[at..]).filter(|end| end.len() > 1);
    ends.map(|end| format!("…{end}")).find(|end| fits(end)).map_or(path.into(), Cow::Owned)
}

/// [`parts_within`] for a detail that ends with a command, whose letters are wider than the others. One that is
/// nothing else is only shortened if it is a path: its words are none of a sentence.
pub fn code_within<'a>(detail: &'a str, code: &str, room: f32) -> Cow<'a, str> {
    if code == detail {
        return path_within(detail, room, type_::CODE);
    }
    let ends = !code.is_empty() && detail.ends_with(code);
    let Some((before, _)) = detail.rsplit_once(" · ").filter(|_| ends) else { return parts_within(detail, room) };
    let said = rune::text::advance(&detail[..detail.len() - code.len()], type_::HINT);
    if said + rune::text::advance(code, type_::CODE) <= room { detail.into() } else { parts_within(before, room) }
}

/// A detail that begins with a folder, in this room. The beginning of the path gives way first, as most begin
/// alike, and then the other parts, which tell those in one folder apart.
pub fn folder_within(detail: &str, room: f32) -> Cow<'_, str> {
    let fits = |words: &str| rune::text::advance(words, type_::HINT) <= room;
    let folder = detail.split(" · ").next().unwrap_or(detail);
    // From the longest to its name alone.
    let ends = |words: &str| -> Vec<String> {
        folder.match_indices('/').skip(1).map(|(at, _)| format!("…{}", &words[at..])).collect()
    };
    let whole = [detail.to_string()].into_iter().chain(ends(detail));
    let alone = [folder.to_string()].into_iter().chain(ends(folder));
    let last = ends(folder).pop();
    whole.chain(alone).find(|words| fits(words)).or(last).map_or(folder.into(), Cow::Owned)
}

/// `Old → New` in this room. Both are cut off where they are too long, as the end alone would lose what is
/// new. A part after that, such as whether it is undone, stays.
pub fn change_within(detail: &str, room: f32) -> Cow<'_, str> {
    const TO: &str = " → ";
    let wide = |words: &str| rune::text::advance(words, type_::HINT);
    let Some((was, now)) = detail.split_once(TO).filter(|_| wide(detail) > room) else { return detail.into() };
    let (now, rest) = now.rfind(" · ").map_or((now, ""), |at| now.split_at(at));
    let both = (room - wide(TO) - wide(rest)).max(0.0);
    // What one of them doesn't need is for the other.
    let share = |own: &str, other: &str| (both - wide(other)).max(both / 2.0).min(wide(own));
    let cut = |words: &str, room: f32| {
        if wide(words) <= room {
            return words.to_string();
        }
        let ends: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
        let short = |at: usize| format!("{}…", words[..at].trim_end());
        let fits = ends.partition_point(|at| wide(&short(*at)) <= room);
        short(ends[fits.saturating_sub(1)])
    };
    format!("{}{TO}{}{rest}", cut(was, share(was, now)), cut(now, share(now, was))).into()
}

/// The part of a detail that says why a search found it, in this room: around the first word of the query that is
/// in the detail, and in none of the texts that are `seen` anyway. None if there is no such word.
pub fn passage(detail: &str, seen: &[&str], query: &str, room: f32, font: TextStyle) -> Option<String> {
    let fits = |words: &str| rune::text::advance(words, font) <= room;
    let place = |words: &str, asked: &str| crate::pages::marks(words, asked, 1).first().copied();
    let unseen = |asked: &&str| !seen.iter().any(|words| place(words, asked).is_some());
    let (from, to) = query.split_whitespace().filter(unseen).find_map(|asked| place(detail, asked))?;
    let part = |from: usize, to: usize| {
        let before = if from > 0 { "…" } else { "" };
        match detail[from..to].trim_end_matches([' ', ',', '·']) {
            words if to < detail.len() => format!("{before}{words}…"),
            _ => format!("{before}{}", &detail[from..to]),
        }
    };
    // Words, and the folders of a path.
    let starts = detail[..from].char_indices().rev().filter_map(|(at, c)| match c {
        ' ' => Some(at + 1),
        '/' => Some(at),
        _ => None,
    });
    let mut ends = detail[to..].match_indices([' ', '/']).map(|(at, _)| to + at).chain([detail.len()]);
    let word = ends.clone().next().unwrap_or(detail.len());
    // As much before it as there is room for, and then after it. Of a word that is too long, what was found.
    let start = starts.chain([0]).take_while(|&start| fits(&part(start, word))).last();
    let Some(start) = start else { return Some(format!("…{}", &detail[from..])) };
    let mut end = word;
    while let Some(next) = ends.next().filter(|&next| fits(&part(start, next))) {
        end = next;
    }
    Some(part(start, end))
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
    let (height, pad) = if hint.is_some() { (TALL_ROW, space::S2) } else { (LOW_ROW, 3.0) };
    let labels = col().key("labels").grow(1.0).min_w(keeps).gap(2.0).transition(Transition::none()).child(title);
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

/// Monospaced for addresses, paths and commands, also several of them. All else is in the letters of the page:
/// amounts, states, names, and versions, which only look alike if none of them is guessed at.
fn value_font(value: &str) -> TextStyle {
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
    value_within(u, key, (value, value, exact), sure, query)
}

/// [`value_text`] of which only `shown` is there: see [`path_within`].
pub fn value_within(u: &Ui, key: &str, (whole, value, exact): (&str, &str, &str), sure: bool, query: &str) -> El {
    let p = u.p;
    let font = if sure { value_font(whole) } else { type_::HINT };
    // How much of a version an update changes, as package managers show it.
    let words = match news(value).filter(|_| !sure && query.trim().is_empty()) {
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
    let place = row().key(own.clone()).h(24.0).px(6.0).mr(-6.0).center_y().radius(p.corner(radius::CONTROL));
    let place = place.hover(p.t.hover).press(p.t.press).child(words);
    tipped(u, place, &own, "Type a value", (Side::Top, TIP_DELAY))
}

/// A row for what isn't there, which says why: beside the name if that is short, or else below it,
/// where it can wrap. A reason that is cut off is none.
pub fn absent_row(u: &Ui, key: &str, label: &str, why: &str) -> El {
    // What the narrowest window has beside the room that a name keeps.
    const BESIDE: f32 = 190.0;
    if rune::text::advance(why, type_::VALUE) <= BESIDE {
        return value_row(u, key, label, "", why, false);
    }
    let p = u.p;
    let why = sentence(why);
    let line = text(together(&why)).font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    let why = copyable(p, &format!("{key} why"), &why, line);
    let name = text(together(label)).key("label").wrap();
    row_with(p, key, (name, NAME), Some(why), &Progress::default(), el().key("none"))
}

pub fn value_row(u: &Ui, key: &str, label: &str, hint: &str, value: &str, sure: bool) -> El {
    let words = copyable(u.p, &format!("{key} value"), value, value_text(u, key, (value, ""), sure, ""));
    let words = value_box(words).max_w(380.0);
    let charge = u.s.metrics.number(Metric::BatteryCharge).filter(|_| key == Metric::BatteryCharge.name());
    let words = match charge.zip(u.level_width(0.0)) {
        // As the disks have theirs.
        Some((charge, width)) => {
            let bar = row().key("level-box").w(width).child(charge_meter(u, charge));
            let control = row().key("control").gap(space::S2).center_y().shrink().min_w(0.0).instant_changes();
            control.child(words).child(bar)
        }
        None => words,
    };
    let row = words_row(u.p, key, label, hint, &Progress::default(), words);
    if sure { copied_value(u, key, "Copy value", value, row) } else { row }
}

/// The button that copies the value of this row, for whoever hears it.
fn copy_of(u: &Ui, key: &str, label: &str, hint: &str, value: &str) -> El {
    copy_button(u, key, [&format!("Copy {}", mid_sentence(label)), &format!("{label} copied")], hint, (value, false))
}

/// How long a password or key can be pasted after it was copied, as long as Omarchy keeps a code from a notification.
const KEPT: Duration = Duration::from_secs(60);

/// Copies what may be a password or key. The history of the clipboard leaves it out, and unless something else was
/// copied by then it is taken off the clipboard.
pub(super) fn copy_hidden(value: &str, tx: &mut Tx) {
    tx.copy_secret(value, KEPT);
}

/// A button that copies `value`, which may be one to hide, and what it is called before and after that.
pub fn copy_button(u: &Ui, key: &str, [before, after]: [&str; 2], hint: &str, (value, hides): (&str, bool)) -> El {
    let p = u.p;
    let own = format!("{key} copy");
    let done = u.s.copied.as_ref().is_some_and(|(of, _)| *of == own);
    let (glyph, color) = if done { (&icons::CHECK, p.ok) } else { (&icons::COPY, p.t.text_secondary) };
    let glyph = icon(glyph, 14.0).key(if done { "done" } else { "icon" }).color(color).a11y_hidden();
    let button = row()
        .key(own.clone())
        .size(24.0, 24.0)
        .center()
        .radius(p.corner(6.0))
        .role("button")
        .label(if done { after } else { before })
        .description(Progress::default().about(hint))
        .focusable(true)
        .ringed(p, &own)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed_tx({
            let (own, value) = (own.clone(), value.to_string());
            move |s: &mut AppState, tx: &mut Tx| {
                if hides {
                    copy_hidden(&value, tx)
                } else {
                    tx.copy(value.clone())
                }
                s.copied = Some((own.clone(), None));
            }
        })
        .child(if done { glyph } else { glyph.group_color(p.t.text) });
    let says = match done {
        true if hides => "Copied for 1 minute",
        true => "Copied",
        false => "Copy",
    };
    tipped(u, button, &own, says, (Side::Top, TIP_DELAY))
}

/// `value_row` for what is of use elsewhere, with a button to copy it. The button comes first, so
/// that the values of all rows end at the same edge.
pub fn copied_row(u: &Ui, key: &str, label: &str, hint: &str, value: &str) -> El {
    let p = u.p;
    let button = copy_of(u, key, label, hint, value);
    let words = copyable(p, &format!("{key} value"), value, value_text(u, key, (value, ""), true, ""));
    let words = value_box(words).max_w(350.0);
    let control = row().key("control").gap(space::S1).center_y().min_w(0.0).shrink().instant_changes();
    let control = control.child(button).child(words);
    copied_value(u, key, "Copy value", value, words_row(p, key, label, hint, &Progress::default(), control))
}

/// Its icon ends where the values of other rows do.
pub const COPY_EDGE: f32 = -5.0;

/// What the button that copies a list takes beside it, with the gap.
const BESIDE_LIST: f32 = 44.0;

/// A row for several values, such as addresses, which are too long for the room beside the name.
/// They are below it, where all can be read. None while they are being read, which takes the same room.
pub fn list_row(u: &Ui, metric: Metric, label: &str, values: Option<&str>) -> El {
    let (p, key) = (u.p, metric.name());
    let name = text(together(label)).key("label").wrap();
    let (below, button) = match values {
        Some(values) => {
            // Addresses are in letters of one width, as elsewhere, where that takes no second line: the row
            // must not grow as they come in.
            let fits = rune::text::advance(values, type_::CODE) <= u.name_beside(BESIDE_LIST);
            let font = if fits && value_font(values) == type_::CODE { type_::CODE } else { type_::HINT };
            let words = text(values).font(font).color(p.t.text_secondary).wrap_anywhere();
            let words = copyable(p, &format!("{key} value"), values, words);
            let copied = crate::pages::is_of_use_elsewhere(metric);
            (words, if copied { copy_of(u, key, label, "", values).mr(COPY_EDGE) } else { el().key("none") })
        }
        None => (skeleton_line(p, "reading", type_::HINT, 168.0), el().key("none")),
    };
    let row = row_with(p, key, (name, NAME), Some(below), &Progress::default(), button);
    copied_value(u, key, "Copy value", values.unwrap_or_default(), row)
}

/// Above and below a row that only says something: as much as a [`TALL_ROW`] has around its two lines.
pub const NOTE_PAD: f32 = 10.0;

/// A line under a section's rows.
pub fn note_row(p: Paint, key: &str, note: &str) -> El {
    row().key(key).w_full().px(ROW_PAD).py(NOTE_PAD).radius(p.corner(radius::CONTROL)).child(
        prose(p, note).key("note").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().grow(1.0).min_w(0.0),
    )
}

/// A line that says that all is well.
pub fn good_row(p: Paint, key: &str, note: &str) -> El {
    let check = icon(&icons::CHECK, 16.0).color(p.ok).key("check").a11y_hidden();
    let said = text(note).key("note").font(type_::HINT).color(p.t.text);
    let line = row().key(key).w_full().px(ROW_PAD).py(NOTE_PAD).gap(space::S2).center_y();
    line.radius(p.corner(radius::CONTROL)).child(check).child(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Or a value would jump about as it changes.
    #[test]
    fn all_digits_of_an_amount_are_as_wide() {
        for font in [type_::VALUE, type_::METRIC] {
            let width = |digit: u32| rune::text::advance(&digit.to_string().repeat(8), font);
            assert!((1..10).all(|digit| (width(digit) - width(0)).abs() < 0.01), "{font:?}");
        }
    }

    #[test]
    fn only_addresses_and_paths_are_monospaced() {
        for value in [
            "ssh -p 2222 user@192.0.2.7",
            "192.0.2.7/24",
            "~/Shots",
            "/home/user/My shots",
            "fe80::1",
            "a4:5e:60",
            "1.1.1.1, fe80::1",
        ] {
            assert_eq!(value_font(value), type_::CODE, "{value}");
        }
        for value in ["81%", "-0.25", "1 h", "12/s", "1.25×", "524,288", "8.7 GB of 780 GB free", "2 cores, 4 threads"]
        {
            assert_eq!(value_font(value), type_::VALUE, "{value}");
        }
        // Versions, whatever they are made of.
        for value in ["7.3.10-1-omarchy", "4.6.1-1", "1.3-1 · 2.6 GB", "7.3.10-1 → 7.3.11-1", "03.06 (2026-07-13)"] {
            assert_eq!(value_font(value), type_::HINT, "{value}");
        }
        for value in ["2.0 · 97 MB", "3.5 → 3.7", "7.3.10", "5.1", "1.0rc2", "20260101"] {
            assert_eq!(value_font(value), type_::VALUE, "{value}");
        }
        for value in ["Not running", "Home", "Home5", "Home: attic", "AMD Ryzen 7 7840U", "Can't be connected", ""] {
            assert_eq!(value_font(value), type_::VALUE, "{value}");
        }
    }
}

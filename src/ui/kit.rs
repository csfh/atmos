//! Controls and surfaces, which know nothing of the pages.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::tok::{TextStyle, motion, space};
use rune::{
    Align, Color, Cx, Drag, El, GrowthSpec, Icon, Key, KeyEvent, LoopSpec, Mods, Phase, Shadow, Side, Spring,
    SpringPair, TextEdit, Transition, Tx, Vec2, col, el, icon, row, text, text_input,
};

use crate::hub::Hub;
use crate::live::RECENT;
use crate::metrics::{Action, Kind, Metric, Offered, State, Unit, Work};
use crate::paths::UNIT;
use crate::prefs::Room;
use crate::scale::Scale;
use crate::state::{AppState, Lever, Overlay};
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;

pub const ROW_PAD: f32 = 12.0;
/// The height of buttons, pickers and text fields, so they line up side by side.
pub const CONTROL: f32 = 28.0;
/// How wide the ring is around what has the keyboard.
pub const RING: f32 = 3.0;
/// The size of a switch, and how long a slider is.
pub const SWITCH: (f32, f32) = (36.0, 21.0);
const SLIDER: f32 = 176.0;

/// A key in short, for `Paint::ringed`.
pub fn named(key: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

pub trait Ringed {
    /// The ring around the control `key` while the keyboard is on it. Rune shows it after Tab and the
    /// arrows; `Paint::ringed` is for where the keyboard got in another way.
    fn ringed(self, p: Paint, key: &str) -> El
    where
        Self: Sized,
    {
        self.ringed_at(0.0, p, key)
    }

    /// The same, this far outside of it.
    fn ringed_at(self, offset: f32, p: Paint, key: &str) -> El;
}

impl Ringed for El {
    fn ringed_at(self, offset: f32, p: Paint, key: &str) -> El {
        let ringed = self.focus_ring(RING, offset, p.ring);
        if p.ringed == Some(named(key)) { ringed.outline(RING, offset, p.ring) } else { ringed }
    }
}

/// What drawing a page needs.
pub struct Ui<'a> {
    pub s: &'a AppState,
    pub p: Paint,
    pub cx: &'a Cx<AppState>,
    /// How much larger than usual everything is drawn.
    pub zoom: f32,
    /// How wide the page is.
    pub page: f32,
    /// What lies over the window, such as an open menu. The view mounts it last.
    pub layer: RefCell<Vec<El>>,
}

impl Ui<'_> {
    /// How long a slider is. On a narrow page it leaves the name beside it enough room.
    pub fn slider_width(&self) -> f32 {
        // Beside the longest that a slider says.
        if self.narrow() { self.left_beside(SECONDS + space::S3).clamp(80.0, 108.0) } else { SLIDER }
    }

    /// How wide the bar of a level is, if there is room for one beside what it says in full: how much
    /// of a disk is free.
    pub fn level_width(&self) -> Option<f32> {
        const STUB: f32 = 48.0;
        let said = rune::text::advance("412.3 GB of 930.5 GB free", type_::VALUE);
        Some(self.left_beside(said + space::S2).min(120.0)).filter(|&width| width >= STUB)
    }

    /// What a row has left beside its name and something this wide.
    fn left_beside(&self, taken: f32) -> f32 {
        (self.page - 2.0 * (space::S1 + ROW_PAD) - NAME - space::S6 - taken).floor()
    }

    /// Fewer columns on a narrow page.
    pub fn columns(&self, wide: usize, narrow: usize) -> usize {
        if self.page < 520.0 { narrow } else { wide }
    }

    pub fn narrow(&self) -> bool {
        self.columns(0, 1) == 1
    }

    /// Whether a metric's first value is on its way. Without atmosd none is, and nothing may
    /// look as if it were.
    pub fn reading(&self, metric: Metric) -> bool {
        let metrics = &self.s.metrics;
        metrics.get(metric).state == State::Pending && metrics.value(metric).is_none() && !self.s.alone()
    }
}

/// A key without the slash that would make it a path.
pub fn safe(key: &str) -> String {
    key.replace('/', "∕")
}

// Surfaces

/// The surface everything on a page sits on.
pub fn card(p: Paint) -> El {
    col().w_full().fill(p.t.card).radius(radius::CARD).border(p.hair, p.t.card_border).shadow(1.0, 2.0, p.t.shadow_soft)
}

/// A titled block with free-form content. `aside` is a control for all of it, at the end of the
/// title's line. The title is marked when a search led here.
pub fn block(p: Paint, key: &str, (title, marked): (&str, bool), aside: Option<El>, content: El) -> El {
    /// How far the mark reaches out to the sides.
    const MARKED: f32 = 6.0;
    let block = col().key(key).w_full().gap(space::S2);
    if title.is_empty() {
        return block.child(content);
    }
    let heading = text(title).key("heading").role("heading").level(2).font(type_::SECTION).color(p.t.text_secondary);
    let heading = match marked {
        // The mark reaches out around the words, which stay where they are.
        true => heading
            .color(p.t.text)
            .px(MARKED)
            .ml(space::S1 - MARKED)
            .py(2.0)
            .my(-2.0)
            .self_start()
            .radius(6.0)
            .fill(p.selected),
        false => heading.ml(space::S1),
    };
    let heading = match aside {
        Some(aside) => row()
            .key("title-row")
            .w_full()
            .gap(space::S3)
            .center_y()
            .justify_between()
            .child(heading.min_w(0.0).shrink())
            .child(aside),
        None => heading,
    };
    block.child(heading).child(content)
}

/// A card of rows with hairlines between them.
pub fn rows(p: Paint, rows: Vec<El>) -> El {
    let mut body = card(p).key("card").padding(space::S1);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            body = body.child(separator(p, &format!("sep-{i}")));
        }
        body = body.child(r);
    }
    body
}

/// The line between two rows.
pub fn separator(p: Paint, key: &str) -> El {
    el().key(key).h(p.hair).mx(ROW_PAD).fill(p.t.separator).a11y_hidden()
}

/// Lays tiles out in `n` equal columns.
pub fn grid(key: &str, n: usize, tiles: impl IntoIterator<Item = El>) -> El {
    el().key(key).w_full().equal_columns(n).gap(space::S3).children(tiles.into_iter().map(|t| t.min_w(0.0)))
}

// Rows

/// How a change is going, and where a row is told.
#[derive(Default)]
pub struct Progress<'a> {
    now: Option<&'a Work>,
    /// How it went, once the focus has moved on: see [`AppState::known`].
    known: Option<&'a Work>,
    /// What to do meanwhile, if that is more than wait.
    says: Option<&'static str>,
    /// What a control may take of a row on a narrow page.
    room: Option<f32>,
}

impl<'a> Progress<'a> {
    /// Of all changes with these keys.
    pub fn of(u: &Ui<'a>, keys: impl IntoIterator<Item = impl AsRef<str>>) -> Progress<'a> {
        let s = u.s;
        let mut progress = Progress { room: u.narrow().then(|| u.left_beside(0.0)), ..Progress::default() };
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
            Some(Work::Done(said)) if !said.is_empty() => bare(said),
            _ => bare(hint),
        }
    }

    /// What a control may take of the row, if why it failed is too much to say beside one: on a narrow
    /// page that would be a pillar of a word or two a line. It goes below both then.
    fn below(&self) -> Option<f32> {
        // Two lines beside a slider.
        const BESIDE: f32 = 270.0;
        let Some(Work::Failed(reason)) = self.now else { return None };
        self.room.filter(|_| rune::text::advance(&bare(&sentence(reason)), type_::HINT) > BESIDE)
    }

    /// What to say in place of a row's hint.
    fn line(&self, p: Paint) -> Option<El> {
        let (said, color) = match self.now? {
            Work::Busy => (self.says?.to_string(), p.accent_text),
            Work::Failed(reason) => (sentence(reason), p.danger),
            Work::Done(said) if !said.is_empty() => (said.clone(), p.ok),
            _ => return None,
        };
        let line = prose_to_copy(&said).key("outcome").font(type_::HINT).color(color).wrap_anywhere();
        // To look an error up, or send it to somebody.
        let line = line.selectable(true).selection_color(p.accent.alpha(0.3));
        Some(line.live_region(rune::LiveRegion::Polite).transition(Transition::opacity()))
    }
}

/// A label, a line under it, and a control at the trailing edge. The line is the hint, if there is
/// one, until there is something to say about the last change.
pub fn setting_row(p: Paint, key: &str, label: &str, hint: &str, progress: &Progress, control: El) -> El {
    let hint_line = prose(p, hint).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    // Its name is one of ours, and never so long that it has to be cut off.
    let name = text(together(label)).key("label").wrap();
    row_with(p, key, (name, NAME), (!hint.is_empty()).then_some(hint_line), progress, control)
}

/// A setting row that is a switch as a whole. It says its name and hint itself, so what is written
/// in it isn't read once more.
pub fn switch_row(
    p: Paint,
    key: &str,
    label: &str,
    hint: &str,
    progress: &Progress,
    on: bool,
    flip: impl Fn(&mut AppState) + 'static,
) -> El {
    let hint_line = prose(p, hint).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    let name = text(together(label)).key("label").wrap().a11y_hidden();
    let hint_line = (!hint.is_empty()).then(|| hint_line.a11y_hidden());
    let row = row_with(p, key, (name, NAME), hint_line, progress, toggle_switch(p, key, on));
    switchable(row, p, label, on, flip).description(progress.about(hint))
}

/// A setting row for an item of a list. Its detail comes from the machine and can be endless, so
/// it stays on one line.
/// `code` is the part of the detail that is a command, if any. `icon` is [`ICON`] large, and `query` is
/// what the list is searched for. A row that is `whole` is one
/// control, which says itself what is written in it.
pub fn item_row(
    u: &Ui,
    key: &str,
    icon: Option<El>,
    (label, detail, code): (&str, &str, &str),
    query: &str,
    progress: &Progress,
    (control, whole): (El, bool),
) -> El {
    let p = u.p;
    let silent = |e: El| if whole { e.a11y_hidden() } else { e };
    // In a search, what was found is what to see.
    let line = if code.is_empty() || !query.is_empty() {
        marked(p, detail, query, 1)
    } else {
        prose(p, &detail.replace(code, &format!("`{code}`")))
    };
    let line = line.font(type_::HINT).color(p.t.text_secondary).truncate();
    let line = told_whole(u, line, &format!("{key} hint"), detail, type_::HINT);
    let name = told_whole(u, marked(p, label, query, 1).truncate(), &format!("{key} label"), label, type_::STRONG);
    // A short name leaves its room to the value. While something is done, it has more to say.
    let words = |words, font| rune::text::advance(words, font).ceil() + 1.0;
    let all = words(label, type_::STRONG).max(words(detail, type_::HINT));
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
const NAME: f32 = 120.0;

/// `keeps` is how much of the row stays with its name and hint, however long the value.
fn row_with(p: Paint, key: &str, name: (El, f32), hint: Option<El>, progress: &Progress, control: El) -> El {
    led_row(p, key, None, name, hint, progress, control)
}

/// The icon of a list row, and how far its name is from it.
pub const ICON: f32 = 28.0;
const ICON_GAP: f32 = space::S3;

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
        // Most changes take a few milliseconds; the word is for those that don't.
        title =
            title.child(text("Working…").key("busy").font(type_::CAPTION).color(p.t.text_secondary).enter_delay(0.4));
    }
    let (mut outcome, mut under) = (progress.line(p), None);
    let below = progress.below();
    if below.is_some() {
        under = outcome.take().map(|line| line.w_full());
    }
    // Nothing below the row may move when the outcome comes. It lies over the hint, which keeps
    // its place. Without a hint, the row is just high enough for both lines.
    let (height, pad) = if hint.is_some() { (TALL_ROW, space::S2) } else { (LOW_ROW, 3.0) };
    let labels = col().key("labels").grow(1.0).min_w(keeps).gap(2.0).transition(Transition::none()).child(title);
    let labels = match hint {
        Some(hint) => {
            let hint = hint.grid_cell(0).min_w(0.0).transition(Transition::none()).opacity(if outcome.is_some() {
                0.0
            } else {
                1.0
            });
            let hint = if outcome.is_some() { hint.a11y_hidden() } else { hint };
            let outcome = outcome.map(|line| line.grid_cell(0).min_w(0.0));
            let about = el().key("about").transition(Transition::none());
            labels.child(about.w_full().equal_columns(1).child(hint).children(outcome))
        }
        None => labels.children(outcome),
    };
    let row = row().key(key).w_full().min_h(height).px(ROW_PAD).gap(space::S6).center_y().radius(radius::CONTROL);
    // The control stays the same element, or it would lose the focus when a change fails.
    let taken = if icon.is_some() { ICON + ICON_GAP } else { 0.0 };
    let row = row.children(icon);
    match below {
        Some(room) => row
            .flex_wrap()
            .gaps(space::S1, space::S6)
            .py(space::S2)
            .child(labels.w(NAME))
            .child(control.max_w(room - taken))
            .children(under),
        None => row.py(pad).child(labels).child(control),
    }
}

/// Monospaced for addresses and paths, also several of them. All else is in the letters of the page:
/// amounts, states, names, and versions, which only look alike if none of them is guessed at.
fn value_font(value: &str) -> TextStyle {
    let code = |word: &str| {
        let host = word.split('/').next().unwrap_or(word);
        let address = host.parse::<std::net::Ipv4Addr>().is_ok() || word.contains(':');
        word.starts_with(['~', '/']) || !word.contains(' ') && address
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

/// Keeps the last two words of a sentence together, so that where it wraps, no word is left alone on
/// the last line. Long ones may part, as in a path, or a narrow line would break inside them. Of
/// three words, the first would be left alone instead, so that is only for a last one that is shorter.
pub fn together(words: &str) -> String {
    const LONG: usize = 14;
    match words.rsplit_once(' ') {
        Some((rest, last)) if last.chars().count() <= LONG => {
            let before = rest.rsplit(' ').next().unwrap_or(rest);
            let first = rest.split(' ').next().unwrap_or(rest);
            let apart = match rest.split(' ').count() {
                1 => true,
                2 => last.chars().count() >= first.chars().count(),
                _ => false,
            };
            if apart || before.chars().count() > LONG { words.to_string() } else { format!("{rest}\u{a0}{last}") }
        }
        _ => words.to_string(),
    }
}

/// A text in which `backticks` set a command or a path apart. Both stay on one line if they fit there,
/// so this is not for what can be selected: there are other spaces in it, and joints that nobody sees.
pub fn prose(p: Paint, words: &str) -> El {
    let words = &*together(words);
    let parts: Vec<&str> = words.split('`').collect();
    // One without its other half is a backtick.
    if parts.len() < 3 || parts.len().is_multiple_of(2) {
        return text(words);
    }
    // The fill of code goes a little past its letters. This is as wide, and no line ends at it.
    const ROOM: char = '\u{202f}';
    // Where a path could part.
    const JOINED: &str = "/\u{2060}";
    let (mut said, mut spans) = (String::new(), Vec::new());
    for (i, part) in parts.into_iter().enumerate() {
        if i.is_multiple_of(2) {
            said.push_str(part);
        } else {
            said.push(ROOM);
            let from = said.len();
            said.push_str(&part.replace(' ', "\u{a0}").replace('/', JOINED));
            let code = rune::Span::new(from, said.len()).mono().size(type_::CAPTION.size).color(p.t.text);
            spans.push(code.bg(p.t.control_track, 2.0));
            said.push(ROOM);
        }
    }
    // It is read out as it was written.
    text(said).spans(spans).a11y_value(bare(words))
}

/// [`prose`] for what can be selected, such as why something failed. Only the letters set a command
/// apart, and what is copied has no other characters in it.
pub fn prose_to_copy(words: &str) -> El {
    let parts: Vec<&str> = words.split('`').collect();
    if parts.len() < 3 || parts.len().is_multiple_of(2) {
        return text(words);
    }
    let (mut from, mut spans) = (0, Vec::new());
    for (i, part) in parts.iter().enumerate() {
        if !i.is_multiple_of(2) {
            spans.push(rune::Span::new(from, from + part.len()).mono().size(type_::CAPTION.size));
        }
        from += part.len();
    }
    text(bare(words)).spans(spans)
}

/// What [`prose`] is given, for where there is only one kind of letters. One backtick that has no other
/// half is meant to be there.
pub fn bare(words: &str) -> String {
    if words.matches('`').count().is_multiple_of(2) { words.replace('`', "") } else { words.into() }
}

/// The reading of the row with this key, beside its name. Long ones end in an
/// ellipsis and show in full on hover. `sure` is false for what is only words, such as a remark in its
/// place or a version.
/// `query` is what the list that it is in is searched for. What is `exact` is told in any case.
pub fn value_text(u: &Ui, key: &str, (value, exact): (&str, &str), sure: bool, query: &str) -> El {
    let p = u.p;
    let font = if sure { value_font(value) } else { type_::HINT };
    let words = marked(p, value, query, 1).font(font).color(p.t.text_secondary).shrink().truncate();
    let key = format!("{key} value");
    if exact.is_empty() {
        return told_whole(u, words, &key, value, font);
    }
    tipped(u, words.key(key.clone()), &key, exact, (Side::Top, TIP_DELAY)).description(exact)
}

/// The value of a slider, which can be pressed to type another one. The words end where those of
/// other rows do, and the room around them shows under the pointer.
pub fn typed_value(u: &Ui, key: &str, value: &str) -> El {
    let p = u.p;
    let own = format!("{key} type");
    let words = text(value).key("words").font(value_font(value)).color(p.t.text_secondary);
    let place = row().key(own.clone()).h(24.0).px(6.0).mr(-6.0).center_y().radius(radius::CONTROL);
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
    let why = text(together(why)).key("why").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
    let why = why.selectable(true).selection_color(p.accent.alpha(0.3));
    let name = text(together(label)).key("label").wrap();
    row_with(p, key, (name, NAME), Some(why), &Progress::default(), el().key("none"))
}

pub fn value_row(u: &Ui, key: &str, label: &str, hint: &str, value: &str, sure: bool) -> El {
    let words = value_text(u, key, (value, ""), sure, "").selectable(true).selection_color(u.p.accent.alpha(0.3));
    let words = row().key("value-box").max_w(380.0).min_w(0.0).shrink().justify_end().child(words);
    let charge = u.s.metrics.number(Metric::BatteryCharge).filter(|_| key == Metric::BatteryCharge.name());
    let words = match charge.zip(u.level_width()) {
        // As the disks have theirs.
        Some((charge, width)) => {
            let bar = row().key("level-box").w(width).child(charge_meter(u, charge));
            row().key("control").gap(space::S2).center_y().shrink().min_w(0.0).child(words).child(bar)
        }
        None => words,
    };
    setting_row(u.p, key, label, hint, &Progress::default(), words)
}

/// `value_row` for what is of use elsewhere, with a button to copy it. The button comes first, so
/// that the values of all rows end at the same edge.
pub fn copied_row(u: &Ui, key: &str, label: &str, hint: &str, value: &str) -> El {
    let p = u.p;
    let own = format!("{key} copy");
    let done = u.s.copied.as_ref().is_some_and(|(of, _)| *of == own);
    let (glyph, color) = if done { (&icons::CHECK, p.ok) } else { (&icons::COPY, p.t.text_secondary) };
    let glyph = icon(glyph, 14.0).key(if done { "done" } else { "icon" }).color(color).a11y_hidden();
    let spoken = if done { format!("{label} copied") } else { format!("Copy {}", label.to_lowercase()) };
    let button = row()
        .key(own.clone())
        .size(24.0, 24.0)
        .center()
        .radius(6.0)
        .role("button")
        .label(spoken)
        .description(Progress::default().about(hint))
        .focusable(true)
        .ringed(p, &own)
        .hover(p.t.hover)
        .press(p.t.press)
        .pressed_tx({
            let (own, value) = (own.clone(), value.to_string());
            move |s: &mut AppState, tx: &mut Tx| {
                tx.copy(value.clone());
                s.copied = Some((own.clone(), None));
            }
        })
        .child(if done { glyph } else { glyph.group_color(p.t.text) });
    let button = tipped(u, button, &own, if done { "Copied" } else { "Copy" }, (Side::Top, TIP_DELAY));
    let words = value_text(u, key, (value, ""), true, "").selectable(true).selection_color(p.accent.alpha(0.3));
    let words = row().key("value-box").max_w(350.0).min_w(0.0).shrink().justify_end().child(words);
    let control = row().key("control").gap(space::S1).center_y().min_w(0.0).shrink().child(button).child(words);
    setting_row(p, key, label, hint, &Progress::default(), control)
}

// Shortcuts

/// A key as it looks on a keyboard. `query` is what its list is searched for.
pub fn key_cap(p: Paint, key: &str, query: &str) -> El {
    row()
        .key("cap")
        .h(20.0)
        .min_w(20.0)
        .px(5.0)
        .center()
        .radius(4.0)
        .fill(p.t.control_track)
        .border(p.hair, p.t.card_border)
        .child(marked(p, key, query, 1).key("name").font(type_::CAPTION).color(p.t.text_secondary))
}

/// The keys of a shortcut written like "Super + AudioMute", as people know them.
fn keys_of(shortcut: &str) -> Vec<String> {
    let spaced = |key: &str| {
        let mut out = String::new();
        for c in key.chars() {
            if c.is_ascii_uppercase() && out.ends_with(|last: char| last.is_ascii_lowercase()) {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };
    shortcut.split(" + ").map(spaced).collect()
}

/// Shortcuts of which any one will do. `query` is what their list is searched for.
pub fn shortcuts(p: Paint, all: &[String], query: &str) -> El {
    let query = query.replace('+', " ");
    let mut line = row().key("keys").gap(space::S2).center_y().role("group").label(all.join(" or "));
    for (i, shortcut) in all.iter().enumerate() {
        if i > 0 {
            let or = text("or").key(format!("or-{i}")).font(type_::HINT).color(p.t.text_secondary);
            line = line.child(or.a11y_hidden());
        }
        let caps =
            keys_of(shortcut).into_iter().enumerate().map(|(j, key)| key_cap(p, &key, &query).key(format!("cap-{j}")));
        line = line.child(row().key(format!("shortcut-{i}")).gap(space::S1).center_y().children(caps).a11y_hidden());
    }
    line
}

/// A line under a section's rows.
pub fn note_row(p: Paint, key: &str, note: &str) -> El {
    row().key(key).w_full().px(ROW_PAD).py(space::S2).radius(radius::CONTROL).child(
        prose(p, note).key("note").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().grow(1.0).min_w(0.0),
    )
}

/// A line that says that all is well.
pub fn good_row(p: Paint, key: &str, note: &str) -> El {
    let check = icon(&icons::CHECK, 16.0).color(p.ok).key("check").a11y_hidden();
    let said = text(note).key("note").font(type_::HINT).color(p.t.text);
    let line = row().key(key).w_full().px(ROW_PAD).py(space::S2).gap(space::S2).center_y();
    line.radius(radius::CONTROL).child(check).child(said)
}

// Placeholders

/// Makes `e` a placeholder for what is being read. Most readings are there at once, so it waits
/// a moment before it shows.
pub fn placeholder(p: Paint, e: El) -> El {
    const PULSE: LoopSpec = LoopSpec::opacity(2.0, 0.0, 0.5, 1.0);
    e.fill(p.t.control_track).role("image").label("Reading").looping(PULSE).enter_delay(0.15)
}

/// A placeholder of this size.
pub fn skeleton(p: Paint, key: &str, w: f32, h: f32) -> El {
    placeholder(p, el().key(key).size(w, h).radius(radius::CONTROL.min(h / 2.0)))
}

/// A placeholder as high as a line of text in `font`, so that nothing moves when the text comes.
pub fn skeleton_line(p: Paint, key: &str, font: TextStyle, w: f32) -> El {
    // Its text often has the same key. From no color of its own that would flash on its way there.
    placeholder(p, text("\u{a0}").key(key).font(font).color(p.t.text_secondary).w(w).radius(4.0))
}

/// Room for `59 min 30 s`, the longest time that a slider says.
const SECONDS: f32 = 84.0;

/// Room beside a slider for whatever it can say, so that nothing moves or is cut off on the way.
pub fn said_width(metric: Metric) -> f32 {
    if metric.unit() == Some(Unit::Seconds) { SECONDS } else { 66.0 }
}

/// A setting that is being read, with a placeholder the size of the control it will have.
pub fn skeleton_row(u: &Ui, metric: Metric, label: &str, hint: &str) -> El {
    let p = u.p;
    // Whether to collect is changed in its own way, but it is a switch all the same.
    let changes = metric.writable() || metric == Metric::HistoryCollecting;
    let (w, h) = match metric.kind() {
        Kind::Toggle if changes => (SWITCH.0, SWITCH.1),
        Kind::Choice if changes => {
            let options = u.s.options(metric);
            // A hint beside it wraps as it will beside the control.
            (if side_by_side(u, metric, &options) { segments(&options) } else { 120.0 }, CONTROL)
        }
        Kind::Level if changes => (u.slider_width() + space::S3 + said_width(metric), 8.0),
        _ => (72.0, 12.0),
    };
    let blank = skeleton(p, "reading", w, h);
    let blank = if metric.kind() == Kind::Toggle { blank.radius(h / 2.0) } else { blank };
    setting_row(p, metric.name(), label, hint, &Progress::default(), blank)
}

/// Rows of a list that is being read, in the room it took the last time, with or without `icons`.
pub fn skeleton_items(p: Paint, key: &str, icons: bool, room: Option<Room>) -> Vec<El> {
    const WIDTHS: [f32; 3] = [128.0, 168.0, 104.0];
    let room = room.unwrap_or(Room { rows: WIDTHS.len(), height: WIDTHS.len() as f32 * TALL_ROW });
    if room.rows == 0 {
        // The line that says so.
        let note = skeleton_line(p, "note", type_::HINT, 168.0);
        return vec![row().key(safe(&format!("{key} reading"))).w_full().px(ROW_PAD).py(space::S2).child(note)];
    }
    let height = room.height / room.rows as f32;
    let item = |i: usize| {
        let w = WIDTHS[i % WIDTHS.len()];
        // Both may be shorter where there is less room, instead of pushing the rest out of the card.
        let line = |key: &str, w: f32, h: f32| skeleton(p, key, w, h).w_full().max_w(w);
        let labels = col().key("labels").grow(1.0).min_w(0.0).shrink().gap(space::S2);
        let labels = labels.child(line("label", w, 12.0)).child(line("hint", w * 1.6, 10.0));
        row()
            .key(safe(&format!("{key} reading {i}")))
            .w_full()
            .h(height)
            .px(ROW_PAD)
            .center_y()
            .children(icons.then(|| skeleton(p, "icon", ICON, ICON).radius(radius::CONTROL).mr(ICON_GAP)))
            .child(labels)
            .child(skeleton(p, "control", 56.0, 12.0).ml(space::S3))
    };
    (0..room.rows).map(item).collect()
}

// Buttons

/// A square button with only a picture on it.
pub fn icon_button(p: Paint, key: &str, glyph: &'static Icon, label: &str, size: f32) -> El {
    row()
        .key(key)
        .size(size, size)
        .center()
        .radius(radius::CONTROL.min(size / 4.0))
        .role("button")
        .label(label)
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .child(icon(glyph, 14.0).key("icon").color(p.t.text_secondary).group_color(p.t.text).a11y_hidden())
}

/// The button that makes a page a favorite, or no longer. Among others it says which page, `of`.
pub fn star(u: &Ui, hub: Hub, key: &str, of: Option<&str>) -> El {
    let (p, on) = (u.p, u.s.prefs.is_favorite(hub));
    let says = if on { "Remove from Favorites" } else { "Add to Favorites" };
    let (glyph, color) = if on { (&icons::STAR_FILL, p.accent_text) } else { (&icons::FAVORITES, p.t.text_secondary) };
    let button = row()
        .key(key)
        .size(CONTROL, CONTROL)
        .center()
        .radius(radius::CONTROL)
        .role("button")
        .label(of.map_or(says.into(), |of| format!("{says}: {of}")))
        .focusable(true)
        .ringed(p, key)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.92)
        .pressed(move |s: &mut AppState| s.toggle_favorite(hub))
        .child(icon(glyph, 16.0).key("star").color(color).group_color(if on { p.accent_text } else { p.t.text }));
    tipped(u, button, key, says, (Side::Bottom, TIP_DELAY))
}

/// How a control is pressed: by the pointer and Space, as Rune has it, and by Enter too. Rune only
/// lets Enter press the items of lists, menus and grids, which don't need this.
pub trait Pressed {
    fn pressed(self, f: impl Fn(&mut AppState) + 'static) -> El;
    fn pressed_tx(self, f: impl Fn(&mut AppState, &mut Tx) + 'static) -> El;
}

impl Pressed for El {
    fn pressed(self, f: impl Fn(&mut AppState) + 'static) -> El {
        self.pressed_tx(move |s, _| f(s))
    }

    fn pressed_tx(self, f: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
        let f = Rc::new(f);
        let by_enter = f.clone();
        self.on_press_tx(move |s: &mut AppState, tx: &mut Tx| f(s, tx)).on_key(
            move |s: &mut AppState, ev: &KeyEvent, tx| {
                let enter = ev.key == Key::Enter && ev.mods == Mods::default();
                // Held down, it presses once.
                if enter && !tx.key_repeat() {
                    by_enter(s, tx);
                }
                enter
            },
        )
    }
}

/// What atmosd says went wrong, as a sentence of its own. It writes its reasons to follow a colon.
pub fn sentence(reason: &str) -> String {
    let first = reason.split(' ').next().unwrap_or_default();
    let mut rest = reason.chars();
    match rest.next() {
        // Not the name of a program or a file.
        Some(_) if first == UNIT => reason.to_string(),
        Some(c) if first.chars().all(|c| c.is_alphabetic() || c == '\'') => c.to_uppercase().chain(rest).collect(),
        _ => reason.to_string(),
    }
}

/// `kind` says how much a button stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Quiet,
    Plain,
    Strong,
    Danger,
}

pub fn button(p: Paint, key: &str, label: &str, weight: Weight, enabled: bool) -> El {
    let p = if enabled { p } else { p.unringed() };
    let button = row()
        .key(key)
        .h(CONTROL)
        .px(if weight == Weight::Quiet { space::S2 } else { space::S3 })
        .center()
        .radius(radius::CONTROL)
        .role("button")
        .label(label)
        .focusable(enabled)
        .ringed(p, key)
        .disabled(!enabled);
    let wash = (p.t.hover, p.t.press);
    let (button, ink, (hover, press)) = match weight {
        // In the color of what is said, not of what is told about it: a row says "In use" beside
        // "Remove", and only one of them can be pressed.
        Weight::Quiet => (button, p.t.text, wash),
        Weight::Plain => {
            (button.fill(p.raised).border(p.hair, p.t.card_border).shadow(1.0, 1.0, p.t.shadow_soft), p.t.text, wash)
        }
        Weight::Strong => (button.fill(p.accent), p.on_accent, p.shades(p.accent, p.on_accent)),
        Weight::Danger => (button.fill(p.danger_fill), p.on_danger, p.shades(p.danger_fill, p.on_danger)),
    };
    // It comes with its button. Fading in once more, it would be read late.
    let label = text(label).key("label").font(type_::LABEL).color(ink).transition(Transition::none()).a11y_hidden();
    let button = button.child(label);
    if enabled { button.hover(hover).press(press).press_scale(0.97) } else { button.dim(0.5) }
}

/// The look of a switch. What holds it, `key`, is what is pressed, but the focus ring is here.
pub fn toggle_switch(p: Paint, key: &str, on: bool) -> El {
    let ((w, h), knob) = (SWITCH, 17.0);
    let inset = (h - knob) / 2.0;
    el().key("switch")
        .size(w, h)
        .radius(h / 2.0)
        .fill(if on { p.accent } else { p.t.control_off })
        .motion(motion::SNAPPY)
        .ringed(p, key)
        .a11y_hidden()
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute(if on { w - knob - inset } else { inset }, inset)
                .radius(knob / 2.0)
                .fill(if on { p.knob_on } else { p.t.knob })
                .shadow(1.0, 2.0, p.t.knob_shadow),
        )
}

/// Before a tooltip shows on something that can be told without it.
pub const TIP_DELAY: f32 = 0.4;

/// Has a tooltip say `what` on `side` of `e`, which has this key, once the pointer has rested on
/// it for `delay` seconds.
pub fn tipped(u: &Ui, e: El, key: &str, what: &str, (side, delay): (Side, f32)) -> El {
    if u.s.tip.as_deref() == Some(key) {
        tip(u, key, what, "", side);
    }
    pointed(e, key, delay)
}

/// `tipped`, for what also has a shortcut, written like "Alt + Left".
pub fn tipped_with(u: &Ui, e: El, key: &str, what: &str, shortcut: &str, (side, delay): (Side, f32)) -> El {
    if u.s.tip.as_deref() == Some(key) {
        tip(u, key, what, shortcut, side);
    }
    pointed(e.shortcut_hint(shortcut.replace(' ', "")), key, delay)
}

/// Has a tooltip say the whole of a text, `e`, while it is cut off. It gets `key`, which no other
/// text on the page may have, and `font` is what it is set in.
pub fn told_whole(u: &Ui, e: El, key: &str, words: &str, font: TextStyle) -> El {
    if u.s.tip.as_deref() == Some(key) && cut_off(u, key, words, font) {
        tip(u, key, words, "", Side::Top);
    }
    pointed(e.key(key), key, TIP_DELAY)
}

/// Remembers that the pointer rests on `e`, once it has for `delay` seconds. What it only passes, as
/// a list scrolls under it, isn't told: each time would draw the whole page again.
fn pointed(e: El, key: &str, delay: f32) -> El {
    let key = key.to_string();
    let wait = Duration::from_secs_f32(delay);
    e.hover_delays(wait, Duration::ZERO).on_hover_change(move |s: &mut AppState, inside, _| {
        if inside {
            s.tip = Some(key.clone());
        } else if s.tip.as_ref() == Some(&key) {
            s.tip = None;
        }
    })
}

fn tip(u: &Ui, key: &str, what: &str, shortcut: &str, side: Side) {
    if u.s.overlay.is_none() {
        show_tip(u, key, what, shortcut, side, 0.0, 6.0);
    }
}

fn show_tip(u: &Ui, key: &str, what: &str, shortcut: &str, side: Side, delay: f32, gap: f32) {
    let p = u.p;
    // It grows from what it is about.
    let (origin, slide) = match side {
        Side::Top => (Vec2::new(0.5, 1.0), space::S1),
        Side::Bottom => (Vec2::new(0.5, 0.0), -space::S1),
        Side::Left => (Vec2::new(1.0, 0.5), 0.0),
        Side::Right => (Vec2::new(0.0, 0.5), 0.0),
    };
    let caps = keys_of(shortcut).into_iter().filter(|key| !key.is_empty()).enumerate().map(|(i, key)| {
        let name = text(key).key("name").font(type_::CAPTION).color(p.t.bg);
        row().key(format!("cap-{i}")).h(16.0).min_w(16.0).px(space::S1).center().radius(4.0).child(name)
    });
    let caps = caps.map(|cap| cap.fill(p.t.bg.alpha(0.16)));
    let tip = row()
        .key("tip")
        .gap(space::S1)
        .center_y()
        .max_w(280.0)
        .px(space::S2)
        .py(5.0)
        .radius(6.0)
        .fill(p.t.text)
        .enter_delay(delay)
        // Whoever can't see it hears the name of what it is about.
        .a11y_hidden()
        .child(text(what).key("what").font(type_::HINT).color(p.t.bg).wrap_anywhere().shrink().min_w(0.0))
        .children(caps);
    u.layer.borrow_mut().push(pops(tip, origin, slide).anchored(key, side, Align::Center, gap));
}

/// How high a text is that wraps at `w`, also inside a word that is too long for a line.
fn height(words: &str, font: TextStyle, w: f32) -> f32 {
    let breaks = rune::text::RichLayoutOptions::new().wrap_anywhere();
    rune::text::measure_with(words, &[], font, Some(w), breaks).1
}

fn cut_off(u: &Ui, key: &str, words: &str, font: TextStyle) -> bool {
    let Some([w, h]) = u.cx.layout_size(key) else { return false };
    let one_line = h < 2.0 * font.size;
    rune::text::advance(words, font) > w + 0.5 && (one_line || height(words, font, w) > h + 1.0)
}

/// Makes `e` the thing that is pressed to flip something.
pub fn switchable(e: El, p: Paint, label: &str, on: bool, flip: impl Fn(&mut AppState) + 'static) -> El {
    e.role("switch").label(label).checked(on).focusable(true).hover(p.t.hover).press(p.t.press).pressed(flip)
}

// Choices

/// The room around the segments of a control and between them: the one under the pointer doesn't touch
/// the chosen one.
const SEGMENTS_PAD: f32 = 2.0;
/// How wide all of them are, with the room around them.
fn segments(options: &[Offered]) -> f32 {
    options.len() as f32 * (segment(options) + SEGMENTS_PAD) + SEGMENTS_PAD
}

/// How wide each of them is.
fn segment(options: &[Offered]) -> f32 {
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    (longest as f32 * 7.0 + 22.0).max(52.0)
}

/// A few exclusive choices, with a thumb that slides to the chosen one.
pub fn segmented(
    p: Paint,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let (h, pad) = (CONTROL, SEGMENTS_PAD);
    let seg = segment(options);
    let chosen = options.iter().position(|o| o.value == now);

    let mut control = el()
        .key(format!("{key}-options"))
        .role("radiogroup")
        .label(label)
        .focus_group()
        .size(segments(options), h)
        .padding(pad)
        .radius(radius::CONTROL)
        .fill(p.t.control_track)
        .motion(motion::SNAPPY);
    if let Some(i) = chosen {
        control = control.child(
            el().key("thumb")
                .size(seg, h - 2.0 * pad)
                .absolute(pad + i as f32 * (seg + pad), pad)
                .radius(radius::CONTROL - pad)
                .fill(p.raised)
                .border(p.hair, p.t.card_border)
                .shadow(1.0, 2.0, p.t.shadow)
                .lead(motion::LEAD, motion::DEFAULT)
                .a11y_hidden(),
        );
    }
    let each = options.iter().enumerate().map(|(i, option)| {
        let on = chosen == Some(i);
        let (choose, value) = (choose.clone(), option.value.clone());
        let own = format!("{key}-{}", safe(&option.value));
        el().key(own.clone())
            .role("radio")
            .label(option.label.clone())
            .checked(on)
            .focusable(true)
            .focus_selected(on)
            .ringed(p, &own)
            .size(seg, h - 2.0 * pad)
            .center()
            .radius(radius::CONTROL - pad)
            .hover(if on { Color::TRANSPARENT } else { p.t.hover })
            .press(if on { Color::TRANSPARENT } else { p.t.press })
            .on_press(move |s: &mut AppState| choose(s, &value))
            .child(
                text(option.label.clone())
                    .key("name")
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .group_color(p.t.text)
                    .a11y_hidden(),
            )
    });
    control.child(row().key("segments").gap(pad).children(each))
}

/// Whether options are few and short enough to show side by side. What the machine offers comes and
/// goes, and the control must not change with it: a second microphone doesn't turn a menu into
/// buttons.
pub fn side_by_side(u: &Ui, metric: Metric, options: &[Offered]) -> bool {
    if metric.options().is_none() || u.narrow() {
        return false;
    }
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    (2..=4).contains(&options.len()) && longest * options.len() <= 36
}

/// The height of an option in a menu, and how far a menu is from what opened it.
const OPTION: f32 = 28.0;
const MENU_GAP: f32 = 4.0;
/// The widest a menu gets, which fits the narrowest window at the largest text size, and what an
/// option has beside its name.
const MENU_MAX: f32 = 340.0;
const BESIDE_NAME: f32 = 8.0 + space::S2 + 6.0 + space::S3 + 14.0;
/// With more options than this a menu can be searched.
const SEARCHED: usize = 12;
pub const MENU_FIND: &str = "menu-find";

/// A button that shows the chosen option and opens a menu of all of them.
pub fn picker(
    u: &Ui,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    let p = u.p;
    let key = safe(key);
    let trigger_key = format!("{key}-trigger");
    let open = matches!(&u.s.overlay, Some(Overlay::Menu(of)) if *of == key);
    let chosen = options.iter().find(|o| o.value == now);
    let shown = chosen.map_or(now, |o| o.label.as_str());
    let picture = chosen.and_then(|o| option_icon(u, o, options));
    let (menu, many, chosen) = (key.clone(), options.len() > SEARCHED, now.to_string());
    let own = trigger_key.clone();
    // With what is typed on it, it opens where that leads. It chooses nothing by itself: one key
    // that went astray would set the time zone, or ask for a password.
    let opens = move |s: &mut AppState, typed: &str, at: Option<String>, tx: &mut Tx| {
        s.note_focus(Some(&own));
        let mut find = TextEdit::new(if many { typed } else { "" });
        find.set_selection(find.text.len(), find.text.len());
        find.focused = many;
        s.fields.insert(MENU_FIND.into(), find);
        s.word = (!typed.is_empty() && !many).then(|| (typed.to_string(), Some(Instant::now())));
        s.overlay = Some(Overlay::Menu(menu.clone()));
        if let Some(at) = &at {
            tx.scroll_center_in_instant(format!("{menu}-menu"), option_key(at));
        }
        s.pointed = at;
    };
    if open {
        open_menu(u, &key, label, options, now, choose);
    }
    let (types, names, now) = (opens.clone(), named_values(options), now.to_string());
    let from = names.iter().position(|(_, value)| *value == chosen);
    row()
        .key(trigger_key.clone())
        .h(CONTROL)
        .min_w(120.0)
        .max_w(240.0)
        .pl(space::S3)
        .pr(space::S2)
        .gap(space::S2)
        .center_y()
        .justify_between()
        .radius(radius::CONTROL)
        .fill(p.raised)
        .border(p.hair, p.t.card_border)
        .shadow(1.0, 1.0, p.t.shadow_soft)
        .role("combobox")
        .label(label)
        .a11y_value(shown)
        .expanded(open)
        .focusable(true)
        .ringed(p, &trigger_key)
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| opens(s, "", Some(chosen.clone()), tx))
        .on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if ev.key == Key::Enter && ev.mods == Mods::default() {
                if !tx.key_repeat() {
                    types(s, "", Some(now.clone()), tx);
                }
                return true;
            }
            let Some(typed) = letter(ev).filter(|typed| *typed != "/") else { return false };
            let at = begins(&names, typed, from);
            // A long one is searched for it.
            if !many && at.is_none() {
                return false;
            }
            types(s, typed, at.filter(|_| !many), tx);
            true
        })
        .child(row().key("now").gap(space::S2).center_y().shrink().min_w(0.0).children(picture).child(told_whole(
            u,
            text(shown).font(type_::LABEL).color(p.t.text).shrink().truncate().a11y_hidden(),
            &format!("{key} now"),
            shown,
            type_::LABEL,
        )))
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

/// The letter that a key types, if it isn't part of a shortcut.
fn letter(ev: &KeyEvent) -> Option<&str> {
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo);
    match &ev.key {
        Key::Text(typed) if plain && !typed.trim().is_empty() => Some(typed),
        _ => None,
    }
}

/// The name of each option in small letters, and its value.
fn named_values(options: &[Offered]) -> Rc<[(String, String)]> {
    options.iter().map(|o| (o.label.to_lowercase(), o.value.clone())).collect()
}

/// The first option that begins with what was typed. A single letter leads on `from` an option to
/// the next one.
fn begins(names: &[(String, String)], typed: &str, from: Option<usize>) -> Option<String> {
    let typed = typed.to_lowercase();
    let skip = from.filter(|_| typed.chars().count() == 1).map_or(0, |i| i + 1);
    let mut order = names.iter().skip(skip).chain(names.iter().take(skip));
    order.find(|(name, _)| name.starts_with(&typed)).map(|(_, value)| value.clone())
}

fn option_key(value: &str) -> String {
    format!("option-{}", safe(value))
}

fn name_key(value: &str) -> String {
    format!("{} name", option_key(value))
}

/// How large the icon of an option is.
const OPTION_ICON: f32 = 16.0;

/// Draws an app's icon in its place, if it has one.
pub fn app_icon(u: &Ui, file: &str, place: El) -> Option<El> {
    let image = if file.is_empty() { None } else { u.s.pictures.borrow_mut().of(file.as_ref()) };
    // It draws nothing for the moment until it is ready.
    Some(place.pixels_fit(image?.pixels(), rune::SurfaceFit::Fit))
}

/// The icon of an option. Where only others have one it gets a plain one, so that names line up.
fn option_icon(u: &Ui, option: &Offered, options: &[Offered]) -> Option<El> {
    if options.iter().all(|o| o.icon.is_empty()) {
        return None;
    }
    let place = || el().key("icon").size(OPTION_ICON, OPTION_ICON).a11y_hidden();
    let plain = || place().child(icon(&icons::APPLICATIONS, OPTION_ICON).key("glyph").color(u.p.t.text_secondary));
    Some(app_icon(u, &option.icon, place()).unwrap_or_else(plain))
}

/// How high an option is that wraps its name, beside an icon or not.
fn wrapped(label: &str, icon: bool) -> f32 {
    let beside = BESIDE_NAME + if icon { OPTION_ICON + space::S2 } else { 0.0 };
    let words = height(label, type_::BODY, MENU_MAX - beside);
    (words + 10.0).max(OPTION)
}

/// One option of a menu, `i` of `count`. `on` is the chosen one. A long name wraps, unless all
/// options must be of the same height.
/// `query` is what a menu that is searched, where names don't wrap, is searched for.
fn option_row(
    p: Paint,
    option: &Offered,
    picture: Option<El>,
    on: bool,
    (i, count): (usize, usize),
    query: Option<&str>,
) -> El {
    let wraps = query.is_none();
    let name = marked(p, &option.label, query.unwrap_or_default(), 1)
        .key(name_key(&option.value))
        .font(type_::BODY)
        .color(p.t.text)
        .shrink();
    let name = if wraps { name.wrap_anywhere().min_w(0.0) } else { name.truncate() };
    row()
        .key(option_key(&option.value))
        .role("option")
        .label(option.label.clone())
        .checked(on)
        .position_in_set(i + 1, count)
        .h(if wraps { wrapped(&option.label, picture.is_some()) } else { OPTION })
        .w_full()
        .pl(space::S2)
        .pr(6.0)
        .gap(space::S3)
        .center_y()
        .justify_between()
        .radius(5.0)
        .press(p.t.press)
        .child(
            row().key("what").gap(space::S2).center_y().shrink().min_w(0.0).children(picture).child(name.a11y_hidden()),
        )
        .child(
            icon(&icons::CHECK, 14.0)
                .key("check")
                .color(p.accent_text)
                .opacity(if on { 1.0 } else { 0.0 })
                .a11y_hidden(),
        )
}

fn open_menu(
    u: &Ui,
    key: &str,
    label: &str,
    options: &[Offered],
    now: &str,
    choose: impl Fn(&mut AppState, &str) + Clone + 'static,
) {
    let p = u.p;
    let trigger = format!("{key}-trigger");
    let searched = options.len() > SEARCHED;
    let pictures = options.iter().any(|o| !o.icon.is_empty());
    let pick = move |s: &mut AppState, value: &str| {
        s.overlay = None;
        choose(s, value);
    };
    let menu = col()
        .key(format!("{key}-menu"))
        .label(label)
        .fill(p.menu)
        .focus_return(&trigger)
        .modal(true, |s: &mut AppState| s.overlay = None);
    let menu = floating(p, menu);
    let listbox = col()
        .key("listbox")
        .role("listbox")
        .label(label)
        .w_full()
        .max_h(300.0)
        .min_h(0.0)
        .shrink()
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(12.0)
        .scroll_margin(12.0)
        // Not on the menu, whose shadow it would cut off.
        .clip_rounded(radius::CARD);
    let list = col().key("options").w_full().padding(4.0).gap(1.0);
    let menu = if searched {
        search_menu(u, options, now, menu, listbox, list, pick)
    } else {
        // It opens with the highlight on what is chosen, or on what was typed. Rune would show that
        // only at the first arrow, which then wouldn't move it, so it is drawn here until something
        // else has it.
        let start = u.s.pointed.as_deref();
        let names = named_values(options);
        let rows = options.iter().enumerate().map(|(i, option)| {
            let on = option.value == now;
            let (pick, value) = (pick.clone(), option.value.clone());
            let row = option_row(p, option, option_icon(u, option, options), on, (i, options.len()), None)
                .focusable(true)
                .focus_selected(option.value == start.unwrap_or(now))
                .on_press(move |s: &mut AppState| pick(s, &value));
            if start == Some(option.value.as_str()) {
                return row.fill(p.selected);
            }
            row.focus_highlight(p.selected).on_hover(|s: &mut AppState| s.pointed = None)
        });
        // The letters that opened it. When more follow, its options are built again: then the focus,
        // which can't be sent anywhere, goes to the one that they lead to.
        let typed = u.s.word.as_ref().map_or("", |(typed, _)| typed);
        let list = if typed.is_empty() { list } else { list.key(safe(&format!("options {typed}"))) };
        let listbox = listbox.focus_return(option_key(start.unwrap_or(now)));
        let listbox = listbox.focus_group().on_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            /// Letters that follow each other this fast are one word.
            const PAUSE: Duration = Duration::from_secs(1);
            if let Some((typed, at)) = &mut s.word
                && let Some(more) = letter(ev).filter(|_| at.is_some_and(|at| at.elapsed() < PAUSE))
            {
                *at = Some(Instant::now());
                // The same one again leads on to the next option.
                let again = typed.to_lowercase().ends_with(&more.to_lowercase())
                    && begins(&names, &format!("{typed}{more}"), None).is_none();
                let now = names.iter().position(|(_, value)| Some(value) == s.pointed.as_ref());
                let word = if again { more.to_string() } else { format!("{typed}{more}") };
                if let Some(to) = begins(&names, &word, now) {
                    typed.push_str(more);
                    s.pointed = Some(to);
                    tx.instant();
                }
                return true;
            }
            if let Some((_, at)) = &mut s.word {
                *at = None;
            }
            // Enter and Space choose it, and Escape closes the menu.
            let moves = match &ev.key {
                Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => true,
                Key::Text(typed) => !typed.trim().is_empty(),
                _ => false,
            };
            if moves {
                s.pointed = None;
                tx.instant();
            }
            false
        });
        menu.min_w(200.0).max_w(MENU_MAX).child(listbox.child(list.children(rows)))
    };
    // The side is chosen for all options, so that searching them doesn't move the menu.
    let rows = if searched {
        options.len() as f32 * (OPTION + 1.0)
    } else {
        options.iter().map(|o| wrapped(&o.label, pictures) + 1.0).sum()
    };
    let rows = rows - 1.0 + 8.0;
    let find = if searched { CONTROL + space::S2 } else { 0.0 };
    let height = rows.min(300.0) + find;
    let (side, room) = menu_side(u, &trigger, height);
    // It stands on what opened it, so its top, with the search field, would sink as results go.
    let menu = if searched && side == Side::Top { menu.min_h(height.min(room)) } else { menu };
    let (edge, slide) = if side == Side::Top { (1.0, space::S2) } else { (0.0, -space::S2) };
    let menu = pops(menu, Vec2::new(1.0, edge), slide).anchored_fit(trigger, side, Align::End, MENU_GAP);
    let mut layer = u.layer.borrow_mut();
    layer.push(scrim(&format!("{key}-scrim"), Color::TRANSPARENT));
    layer.push(menu);
    drop(layer);
    if searched {
        tell_option(u, key, options);
    }
}

/// Tells the highlighted option in full if its name is cut off: beside the menu, where it hides
/// nothing, or else below the option.
fn tell_option(u: &Ui, key: &str, options: &[Offered]) {
    /// The most a tooltip takes, and how far the name is from the edge of the menu.
    const ROOM: f32 = 280.0 + 8.0;
    const INSET: f32 = 4.0 + space::S2;
    let Some(option) = options.iter().find(|o| Some(&o.value) == u.s.pointed.as_ref()) else { return };
    let name = name_key(&option.value);
    if cut_off(u, &name, &option.label, type_::BODY) {
        let left = u.cx.window_layout_with(&format!("{key}-menu"), |[x, ..]| x).unwrap_or(0.0);
        let side = if left / u.zoom > ROOM { Side::Left } else { Side::Bottom };
        let gap = if side == Side::Left { INSET + 6.0 } else { 6.0 };
        show_tip(u, &name, &option.label, "", side, TIP_DELAY, gap);
    }
}

/// Lets the pointer take the highlight, which is what `highlight` holds, to `e`. Only by moving:
/// rows that scroll by under a pointer at rest must not take it from the arrow keys.
pub fn pointable(e: El, highlight: fn(&mut AppState) -> &mut Option<String>, to: String) -> El {
    e.on_pointer_move_local(move |s: &mut AppState, _, tx| {
        let now = highlight(s);
        if now.as_ref() == Some(&to) {
            tx.live_only();
        } else {
            *now = Some(to.clone());
        }
    })
}

/// Fills a menu that is searched. The keyboard stays in its field, where the arrows move a
/// highlight through the options, the pointer moves the same one, and Enter chooses it. Only the
/// options in view are built: there are hundreds of time zones.
fn search_menu(
    u: &Ui,
    options: &[Offered],
    now: &str,
    menu: El,
    listbox: El,
    list: El,
    pick: impl Fn(&mut AppState, &str) + Clone + 'static,
) -> El {
    /// How many options Page Up and Page Down pass.
    const PAGE: isize = 9;
    let p = u.p;
    let query = u.s.typed(MENU_FIND).trim().to_lowercase();
    let found: Rc<[Offered]> = crate::pages::options(options, &query).into_iter().cloned().collect();
    // The highlighted option, which is the first one after the search has changed.
    let at =
        |s: &AppState, found: &[Offered]| found.iter().position(|o| Some(&o.value) == s.pointed.as_ref()).unwrap_or(0);
    let pointed = found.get(at(u.s, &found)).map(|o| o.value.clone());

    let (by_key, by_enter, choose) = (found.clone(), found.clone(), pick.clone());
    let mut input = field(p, u.s, MENU_FIND, "Search", "Search")
        .on_input_change(|s: &mut AppState, tx: &mut Tx| {
            no_blank(s.field(MENU_FIND));
            s.pointed = None;
            tx.scroll_to_y("listbox", 0.0);
        })
        .on_input_key(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let by = match ev.key {
                _ if ev.mods.cmd || ev.mods.ctrl => return false,
                Key::Down => 1,
                Key::Up => -1,
                Key::PageDown => PAGE,
                Key::PageUp => -PAGE,
                Key::Home if !ev.mods.shift => isize::MIN,
                Key::End if !ev.mods.shift => isize::MAX,
                _ => return false,
            };
            tx.instant();
            let last = by_key.len().saturating_sub(1);
            if let Some(option) = by_key.get(at(s, &by_key).saturating_add_signed(by).min(last)) {
                s.pointed = Some(option.value.clone());
                tx.scroll_into_view_in("listbox", option_key(&option.value));
            }
            true
        })
        .on_submit(move |s: &mut AppState, _: &mut Tx| {
            if let Some(option) = by_enter.get(at(s, &by_enter)) {
                choose(s, &option.value);
            }
        });
    if let Some(value) = &pointed {
        input = input.active_descendant(option_key(value));
    }
    let clear = |s: &mut AppState| {
        s.empty_field(MENU_FIND);
        s.pointed = None;
    };
    let find = find_box(p, "menu-find-box", u.s.fields.get(MENU_FIND), input, None, clear);
    // Only heard, as the keyboard stays in the field: how many options are left.
    let said = match found.len() {
        _ if query.trim().is_empty() => String::new(),
        0 => no_match(u.s.typed(MENU_FIND)),
        1 => "1 option".into(),
        n => format!("{n} options"),
    };
    let find = row().key("find").w_full().px(space::S2).pt(space::S2).child(find).child(heard(said));

    let listbox = if found.is_empty() {
        listbox.child(list.child(note_row(p, "none", &no_match(u.s.typed(MENU_FIND))).a11y_hidden()))
    } else {
        let (count, now, keys) = (found.len(), now.to_string(), found.clone());
        listbox.child(list.growth(GrowthSpec::default()).virtual_rows(
            count,
            OPTION,
            move |_: &AppState, i| option_key(&keys[i].value).into(),
            move |_: &AppState, i| {
                let option = &found[i];
                let highlighted = pointed.as_ref() == Some(&option.value);
                let (pick, value, over) = (pick.clone(), option.value.clone(), option.value.clone());
                let row = option_row(p, option, None, option.value == now, (i, count), Some(&query))
                    .focus_selected(highlighted)
                    .fill(if highlighted { p.selected } else { Color::TRANSPARENT })
                    .on_press(move |s: &mut AppState| pick(s, &value));
                pointable(row, |s| &mut s.pointed, over)
            },
        ))
    };
    // As wide as the longest of all options needs, so that it doesn't change with those in view.
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    let width = (longest as f32 * 7.0 + 52.0).clamp(200.0, MENU_MAX);
    menu.w(width).child(find).child(listbox.preserve_focus_on_press(true))
}

/// Below the trigger, unless a menu this high only fits above it, or fits neither way and has
/// more room there.
fn menu_side(u: &Ui, trigger: &str, height: f32) -> (Side, f32) {
    let [_, top, _, window] = u.cx.layout_with("atmos-window", |r| r).unwrap_or([0.0, 0.0, 0.0, f32::MAX]);
    let side = u.cx.window_layout_with(trigger, move |[_, y, _, h]| {
        let y = y - top;
        let (above, below) = (y - MENU_GAP - 8.0, window - 8.0 - (y + h + MENU_GAP));
        let up = below < height && (above >= height || above > below);
        if up { (Side::Top, above) } else { (Side::Bottom, below) }
    });
    side.unwrap_or((Side::Bottom, height))
}

/// The edge and shadow of what floats over the page: menus, dialogs and toasts. A tight shadow
/// marks the edge, and a wide one lifts it. Don't clip `e` itself: that takes the shadow too.
pub fn floating(p: Paint, e: El) -> El {
    let shadow = |y, blur, spread| Shadow { y, blur, spread, color: p.lift, ..Shadow::default() };
    e.radius(radius::CARD)
        .border(p.hair, p.t.card_border)
        .box_shadow(shadow(10.0, 24.0, -4.0))
        .box_shadow(shadow(3.0, 6.0, -2.0))
}

/// How menus and dialogs come and go: they fade and grow a little from `origin`, a fraction of
/// their size, and `slide` in from that many points away. Leaving is quicker, and stays in place.
pub fn pops(e: El, origin: Vec2, slide: f32) -> El {
    let zoom = Transition::scale_anchor(0.95, origin);
    let enter = zoom.combined(Transition::offset(0.0, slide));
    let springs = SpringPair::new(Spring::new(0.18, 0.0), Spring::new(0.13, 0.0));
    // What is inside comes along. By itself each part would fade in once more, and lag behind.
    e.transition(Transition::asymmetric(enter, zoom).springs(springs)).instant_changes()
}

/// Catches presses beside what is open.
pub fn scrim(key: &str, color: Color) -> El {
    el().key(key)
        .role("none")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(color)
        .a11y_hidden()
        .on_press(AppState::press_outside)
}

// Text fields

/// The text field with this key, bare. [`boxed`] puts it in its box.
pub fn field(p: Paint, s: &AppState, key: &str, label: &str, placeholder: &str) -> El {
    let (blank, own) = (TextEdit::new(""), key.to_string());
    text_input(s.fields.get(key).unwrap_or(&blank), type_::BODY.lh(20.0))
        .key(safe(key))
        .label(label)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.t.text)
        .placeholder(placeholder, p.t.text_secondary)
        .caret(p.accent, p.accent.alpha(0.3))
        .on_edit(rune::edit_access(move |s: &mut AppState| s.field(&own)))
}

pub fn boxed(p: Paint, s: &AppState, key: &str, field: El) -> El {
    let focused = s.fields.get(key).is_some_and(|edit| edit.focused);
    field_box(p, &format!("{}-box", safe(key)), focused).child(field)
}

/// The box of every text field. It shows the ring whenever it is typed in, however it got there.
pub fn field_box(p: Paint, key: &str, focused: bool) -> El {
    row()
        .key(key)
        .h(CONTROL)
        .w_full()
        .px(space::S2)
        .center_y()
        .radius(radius::CONTROL)
        .fill(p.t.control_track)
        .border(p.hair, if focused { p.accent } else { p.t.card_border })
        .outline(RING, 0.0, if focused { p.ring } else { p.ring.alpha(0.0) })
}

/// The box of a field that searches: a glass, what is typed, and a cross that takes it back.
/// `note` stands before the cross.
pub fn find_box(
    p: Paint,
    key: &str,
    edit: Option<&TextEdit>,
    input: El,
    note: Option<String>,
    clear: impl Fn(&mut AppState) + 'static,
) -> El {
    let typed = edit.is_some_and(|edit| !edit.text.is_empty());
    let cross = || icon_button(p, "clear", &icons::CLOSE, "Clear search", 20.0).mr(-space::S1).pressed(clear);
    let note = note.map(|note| text(note).key("count").font(type_::CAPTION).color(p.t.text_secondary));
    field_box(p, key, edit.is_some_and(|edit| edit.focused))
        .gap(6.0)
        .child(icon(&icons::SEARCH, 14.0).key("glass").color(p.t.text_secondary).a11y_hidden())
        .child(input)
        .children(note)
        .children(typed.then(cross))
}

/// Takes a space out of a search that has nothing else: it finds nothing, and would hide what the field
/// is for.
pub fn no_blank(edit: &mut TextEdit) {
    if !edit.text.is_empty() && edit.text.trim().is_empty() {
        edit.clear();
    }
}

/// A text in the results of a search, with what was typed standing out. A color leaves the text as
/// wide as it was, unlike bold letters. `least` is how many letters mean something in the middle of
/// a word.
pub fn marked(p: Paint, words: &str, query: &str, least: usize) -> El {
    let marks = crate::pages::marks(words, query, least).into_iter();
    text(words).spans(marks.map(|(from, to)| rune::Span::new(from, to).color(p.accent_text)).collect::<Vec<_>>())
}

/// Told to whoever listens, as it changes, and not seen. Nothing is told while it is empty.
pub fn heard(words: String) -> El {
    el().key("said").absolute(0.0, 0.0).size(1.0, 1.0).role("status").label(words)
}

/// What a search says that found nothing.
pub fn no_match(query: &str) -> String {
    format!("Nothing matches “{}”", query.trim())
}

// Sliders

const KNOB: f32 = 16.0;

/// Sets a level. Dragging shows where it would go and sets it once, on release: a change can
/// take the machine a moment. `held` says that it is being dragged, and `rests` that it has no effect
/// for now.
pub fn slider(p: Paint, w: f32, lever: Lever, label: &str, value: f64, said: &str, (held, rests): (bool, bool)) -> El {
    let scale = Rc::new(Scale::of(lever.metric));
    let travel = f64::from(w - KNOB);
    let half = f64::from(KNOB) / 2.0;
    let on_knob = move |x: f64, ratio: f64| (x - half - ratio * travel).abs() <= half + 2.0;
    let (by_step, by_limit, asked) = (lever.clone(), lever.clone(), lever.clone());

    let about = label.to_string();
    let (keys, ends) = (scale.clone(), scale.clone());
    slider_look(p, w, &lever, label, value, said, (held, rests))
        .focusable(true)
        .on_step(move |s: &mut AppState, steps, tx| {
            // The knob is where the key took it, also while the key is held.
            tx.instant();
            let now = s.moved(&by_step).or(s.level(&by_step)).unwrap_or(value);
            let next = keys.stepped(now, f64::from(steps));
            if next != now {
                s.nudge(&by_step, next);
            }
        })
        .on_step_limit(move |s: &mut AppState, most, tx| {
            tx.instant();
            let now = s.moved(&by_limit).or(s.level(&by_limit)).unwrap_or(value);
            let end = if most { ends.max } else { ends.min };
            if end != now {
                s.nudge(&by_limit, end);
            }
        })
        .on_key(move |s: &mut AppState, ev: &KeyEvent, _: &mut Tx| {
            let types = ev.key == Key::Enter && ev.mods == Mods::default();
            if types {
                s.ask_value(&asked, &about);
            }
            types
        })
        .hover_group()
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| {
            s.settle_nudge();
            // Where the knob was before the drag: `value` follows the pointer by now.
            let had = s.level(&lever).unwrap_or(value);
            let ratio = scale.place(had);
            let at = |x: f64| scale.at((x - half) / travel);
            match d.phase {
                Phase::Down => {
                    let start = if on_knob(f64::from(d.x), ratio) { had } else { at(f64::from(d.x)) };
                    s.drag = Some((lever.clone(), start));
                }
                Phase::Move => {
                    let start = f64::from(d.start_x);
                    let grab = if on_knob(start, ratio) { start - half - ratio * travel } else { 0.0 };
                    s.drag = Some((lever.clone(), at(f64::from(d.x) - grab)));
                    tx.instant();
                }
                Phase::Up => {
                    let dropped = s.drag.take().filter(|_| !d.cancelled());
                    if let Some((_, v)) = dropped.filter(|(_, v)| *v != had) {
                        s.set_level(&lever, v);
                    }
                }
            }
        })
}

/// A slider that can't be moved, as what it sets has no effect for now.
pub fn still_slider(p: Paint, w: f32, lever: &Lever, label: &str, value: f64, said: &str) -> El {
    slider_look(p.unringed(), w, lever, label, value, said, (false, true)).disabled(true)
}

/// How a slider looks. `held` is while the pointer has it.
fn slider_look(
    p: Paint,
    w: f32,
    lever: &Lever,
    label: &str,
    value: f64,
    said: &str,
    (held, rests): (bool, bool),
) -> El {
    let scale = Scale::of(lever.metric);
    let (min, max) = (scale.min, scale.max);
    let (h, knob, bar) = (22.0, KNOB, 4.0);
    let travel = f64::from(w - knob);
    let half = f64::from(knob) / 2.0;
    let ratio = scale.place(value);
    // Where the fill starts: at zero, for what goes to both sides of it.
    let middle = (min < 0.0 && max > 0.0).then(|| scale.place(0.0));
    let (from, to) = match middle {
        Some(middle) => (half + ratio.min(middle) * travel, half + ratio.max(middle) * travel),
        None => (0.0, half + ratio * travel),
    };
    let key = lever.key();
    el().key(key.clone())
        .role("slider")
        .label(label)
        .range_value(value, min, max)
        .range_step(scale.step)
        .a11y_value(said)
        .size(w, h)
        .radius(h / 2.0)
        .motion(motion::SNAPPY)
        .child(
            el().key("track")
                .size(w, bar)
                .absolute(0.0, (h - bar) / 2.0)
                .radius(bar / 2.0)
                .fill(p.groove)
                .a11y_hidden(),
        )
        .child(
            el().key("fill")
                .size((to - from) as f32, bar)
                .absolute(from as f32, (h - bar) / 2.0)
                .radius(if middle.is_some() { 0.0 } else { bar / 2.0 })
                .fill(if rests && !held { p.t.control_off } else { p.accent })
                .a11y_hidden(),
        )
        .children(middle.map(|middle| {
            el().key("zero")
                .size(2.0, bar + 6.0)
                .absolute((half + middle * travel) as f32 - 1.0, (h - bar) / 2.0 - 3.0)
                .radius(1.0)
                .fill(p.t.text_secondary)
                .a11y_hidden()
        }))
        .child(
            // Says that the knob can be taken, and that it is.
            el().key("halo")
                .size(knob + 8.0, knob + 8.0)
                .absolute((ratio * travel) as f32 - 4.0, (h - knob) / 2.0 - 4.0)
                .radius(knob / 2.0 + 4.0)
                .fill(p.accent.alpha(0.25))
                .group_opacity(if held { 1.0 } else { 0.0 }, 1.0)
                .a11y_hidden(),
        )
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute((ratio * travel) as f32, (h - knob) / 2.0)
                .radius(knob / 2.0)
                .fill(p.t.knob)
                .border(p.hair, p.t.edge)
                .shadow(1.0, 3.0, p.t.knob_shadow)
                .ringed(p, &key)
                .a11y_hidden(),
        )
}

// Readings

/// An icon in a soft square, tinted when what it stands for is on.
pub fn icon_badge(p: Paint, glyph: &'static Icon, on: bool) -> El {
    let (color, fill) = if on { (p.on_accent, p.accent) } else { (p.t.text_secondary, p.t.control_track) };
    badge(glyph, color, fill)
}

/// An icon in a soft square, as large as the icons of lists.
pub fn badge(glyph: &'static Icon, color: Color, fill: Color) -> El {
    let square = row().key("badge").size(ICON, ICON).center().radius(radius::CONTROL).fill(fill).a11y_hidden();
    square.child(icon(glyph, 16.0).key("glyph").color(color))
}

/// A page with nothing on it yet, and how something comes to be on it.
pub fn nothing(p: Paint, key: &str, glyph: &'static Icon, title: &str, how: &str) -> El {
    card(p).key(key).w_full().px(space::S6).py(40.0).child(empty(p, glyph, title, how))
}

/// What stands where there is nothing: why, and what helps.
pub fn empty(p: Paint, glyph: &'static Icon, title: &str, how: &str) -> El {
    col()
        .key("empty")
        .w_full()
        .items_center()
        .gap(space::S3)
        .child(icon_badge(p, glyph, false).size(40.0, 40.0).radius(radius::CARD))
        .child(
            col()
                .key("words")
                .items_center()
                .max_w(270.0)
                .gap(space::S1)
                .child(text(title).key("title").font(type_::HEADING).color(p.t.text).wrap().align(Align::Center))
                .child(
                    text(together(how))
                        .key("how")
                        .font(type_::BODY)
                        .color(p.t.text_secondary)
                        .wrap_anywhere()
                        .align(Align::Center),
                ),
        )
}

/// An icon, a name and a state. The labels are hidden from screen readers: the caller labels the
/// tile as a whole. Without a state it is being read.
pub fn tile(u: &Ui, key: &str, glyph: &'static Icon, label: &str, on: bool, state: Option<&str>) -> El {
    let p = u.p;
    let state = match state {
        None => skeleton_line(p, "state", type_::CAPTION, 40.0),
        Some(state) => {
            let words = text(state).font(type_::CAPTION).color(p.t.text_secondary).truncate();
            told_whole(u, words, &format!("{key} state"), state, type_::CAPTION)
        }
    };
    let labels = col()
        .key("labels")
        .a11y_hidden()
        .grow(1.0)
        .min_w(0.0)
        .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
        .child(state);
    card(p).key(key).child(
        row().key("tile").h(54.0).px(ROW_PAD).gap(space::S3).center_y().child(icon_badge(p, glyph, on)).child(labels),
    )
}

pub const TILE_PAD: f32 = 14.0;

/// One vital: what it is, how much, and `visual` under it. `caption` puts the number in context.
/// What there is none of is being read.
pub fn stat_tile(u: &Ui, key: &str, label: &str, value: Option<String>, caption: Option<String>, visual: El) -> El {
    let p = u.p;
    // What it is about may depend on what the machine has.
    let label = match label {
        "" => skeleton_line(p, "label", type_::LABEL, 64.0),
        label => text(label).key("label").font(type_::LABEL).color(p.t.text_secondary),
    };
    let value = match value {
        None => skeleton_line(p, "value", type_::METRIC, 64.0),
        Some(value) => text(value).key("value").font(type_::METRIC).color(p.t.text),
    };
    let caption = match caption {
        None => skeleton_line(p, "caption", type_::CAPTION, 112.0),
        Some(caption) => {
            let words = text(&*caption).font(type_::CAPTION).color(p.t.text_secondary).truncate();
            told_whole(u, words, &format!("{key} caption"), &caption, type_::CAPTION)
        }
    };
    card(p)
        .key(key)
        .padding(TILE_PAD)
        .gap(2.0)
        .child(label)
        .child(value)
        .child(el().key("visual").w_full().my(6.0).child(visual))
        .child(caption)
}

/// How a level goes from one reading to the next. The window draws for as long as anything moves,
/// and levels move every second or two, so it is as short as still looks like a movement.
pub const LIVE: Spring = Spring::new(0.12, 0.0);

/// A share as it is drawn, in steps that can be seen: a slow drift would keep it moving all the time.
pub fn stepped(ratio: f32) -> f32 {
    (ratio * 200.0).round() / 200.0
}

pub fn meter(p: Paint, label: &str, ratio: f64) -> El {
    meter_in(p, label, ratio, p.level(ratio.clamp(0.0, 1.0) as f32))
}

/// How full the battery is.
pub fn charge_meter(u: &Ui, percent: f64) -> El {
    let running_down = u.s.metrics.text(Metric::BatteryState) == Some("Discharging");
    let left = percent / 100.0;
    meter_in(u.p, "Battery charge", left, u.p.charge(left as f32, running_down))
}

fn meter_in(p: Paint, label: &str, ratio: f64, color: Color) -> El {
    let ratio = ratio.clamp(0.0, 1.0) as f32;
    el().key("meter")
        .role("meter")
        .label(label)
        .range_value(f64::from(ratio), 0.0, 1.0)
        .w_full()
        .h(6.0)
        .radius(3.0)
        .fill(p.t.control_track)
        .clip_rounded(3.0)
        .motion(LIVE)
        .child(el().key("level").w_frac(stepped(ratio)).h(6.0).radius(3.0).fill(color))
}

/// Samples from 0 to 100, each with its time, as a line over a faint fill. The newest is at the
/// right. Without enough of them the line begins further in, so its pace never changes.
/// The scale follows the highest, with a floor so an idle machine draws a low line rather than noise.
pub fn sparkline(p: Paint, label: &str, samples: &[(i64, f32)], height: f32) -> El {
    let ground = el().key("ground").absolute(0.0, height - 1.0).w_full().h(1.0).fill(p.t.control_track).a11y_hidden();
    let frame = el().key("sparkline").role("image").label(label).w_full().h(height).child(ground);
    if samples.len() < 2 {
        return frame; // one sample says nothing about how it went
    }
    let line = trail(samples, height);
    let mut area = line.clone();
    area.extend([[line[line.len() - 1][0], height], [TRAIL, height]]);
    let shape = rune::shape::Shape::new().view_box(TRAIL, height);
    frame.shape(shape.fill(area, p.accent.alpha(0.12)).stroke(line, 1.5, p.accent))
}

/// How wide the line of a [`sparkline`] is before it is stretched to its place.
const TRAIL: f32 = 300.0;

/// The line of a [`sparkline`] from its right end, where the newest sample is.
fn trail(samples: &[(i64, f32)], height: f32) -> Vec<[f32; 2]> {
    let newest = samples.last().map_or(0, |(at, _)| *at);
    let top = samples.iter().map(|(_, v)| *v).fold(20.0, f32::max) * 1.2;
    let y = |v: f32| (1.0 - v / top) * (height - 2.0) + 1.0;
    let x = |at: i64| TRAIL * (1.0 - (newest - at) as f32 / RECENT as f32);
    let mut line: Vec<[f32; 2]> = Vec::new();
    for &(at, v) in samples.iter().rev() {
        let (to, from) = ([x(at), y(v)], line.last().copied());
        if to[0] >= 0.0 {
            line.push(to);
            continue;
        }
        // This one is older than the chart is long, so the line begins where it comes in.
        if let Some(from) = from.filter(|from| from[0] > 0.0) {
            line.push([0.0, to[1] + (from[1] - to[1]) * -to[0] / (from[0] - to[0])]);
        }
        break;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However old the oldest samples are, down to exactly as old as the chart is long.
    #[test]
    fn a_small_chart_stays_in_its_place() {
        for shift in (500..=10_000).step_by(500) {
            let mut samples: Vec<_> = (0..=14).map(|i| (i * 10_000, (i * 7 % 40) as f32)).collect();
            samples.push((140_000 + shift, 20.0));
            let line = trail(&samples, 30.0);
            let within = |[x, y]: &[f32; 2]| (0.0..=TRAIL).contains(x) && (0.0..=30.0).contains(y);
            assert!(line.iter().all(within), "{shift}: {line:?}");
            assert!(line.is_sorted_by(|a, b| a[0] > b[0]), "{shift}: {line:?}");
            assert_eq!((line[0][0], line[line.len() - 1][0]), (TRAIL, 0.0), "{shift}");
        }
    }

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
        for value in ["192.0.2.7/24", "~/Shots", "/home/user/My shots", "fe80::1", "a4:5e:60", "1.1.1.1, fe80::1"] {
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

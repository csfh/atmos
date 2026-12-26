//! What stands in for something that is being read, or tells that something is being done.

use rune::tok::{TextStyle, space};
use rune::{El, LoopSpec, col, el, icon, row, text};

use super::rows::{ICON, ICON_GAP, LOW_ROW, NOTE_PAD, Progress, TALL_ROW, setting_row};
use super::surfaces::rows;
use super::{CONTROL, ROW_PAD, SWITCH, Ui, safe};
use crate::metrics::{Kind, Metric, Unit};
use crate::prefs::Room;
use crate::theme::{Paint, radius, type_};
use crate::ui::icons;

/// Makes `e` a placeholder for what is being read. Most readings are there at once, so it waits
/// a moment before it shows. It begins at its strongest: most are gone before they would get there, and
/// with less motion a loop stays as it begins.
pub fn placeholder(p: Paint, e: El) -> El {
    const PULSE: LoopSpec = LoopSpec::opacity(2.0, 0.0, 1.0, 0.5);
    e.fill(p.blank).role("image").label("Reading").looping(PULSE).enter_delay(0.15)
}

/// Tells that something is being done, such as "Working…". Most changes take a few milliseconds; this is for
/// those that don't, so it waits before it shows. With less motion its circle stands still.
pub fn working(p: Paint, says: &str, font: TextStyle) -> El {
    const TURN: LoopSpec = LoopSpec::rotation(1.0);
    let circle = icon(&icons::WORKING, 12.0).key("circle").color(p.t.text_secondary).looping(TURN).a11y_hidden();
    let says = text(says).key("says").font(font).color(p.t.text_secondary);
    row().key("busy").gap(space::S1).center_y().child(circle).child(says).enter_delay(0.4)
}

/// A placeholder of this size.
pub fn skeleton(p: Paint, key: &str, w: f32, h: f32) -> El {
    placeholder(p, el().key(key).size(w, h).radius(p.corner(radius::CONTROL).min(h / 2.0)))
}

/// A placeholder as high as a line of text in `font`, so that nothing moves when the text comes.
pub fn skeleton_line(p: Paint, key: &str, font: TextStyle, w: f32) -> El {
    // Its text often has the same key. From no color of its own that would flash on its way there.
    placeholder(p, text("\u{a0}").key(key).font(font).color(p.t.text_secondary).w(w).radius(p.corner(4.0)))
}

/// Room for `59 min 30 s`, the longest time that a slider says.
pub(super) const SECONDS: f32 = 84.0;

/// Room for what most sliders say.
pub(super) const SAID: f32 = 66.0;

/// Room beside a slider for whatever it can say, so that nothing moves or is cut off on the way.
pub fn said_width(metric: Metric) -> f32 {
    let minutes = metric.unit() == Some(Unit::Seconds) && metric.range().is_none_or(|(_, most, _)| most > 60.0);
    if minutes { SECONDS } else { SAID }
}

/// A setting that is being read, with a placeholder the size of the control it will have.
pub fn skeleton_row(u: &Ui, metric: Metric, label: &str, hint: &str) -> El {
    let p = u.p;
    // Whether to collect is changed in its own way, but it is a switch all the same.
    let changes = metric.writable() || metric == Metric::HistoryCollecting;
    let (w, h) = match metric.kind() {
        Kind::Toggle if changes => (SWITCH.0, SWITCH.1),
        // A hint beside it wraps as it will beside the control.
        Kind::Choice if changes => (u.control_width(), CONTROL),
        Kind::Level if changes => (u.slider_width() + space::S3 + said_width(metric), 8.0),
        _ => (72.0, 12.0),
    };
    let blank = skeleton(p, "reading", w, h);
    let blank = if metric.kind() == Kind::Toggle { blank.radius(h / 2.0) } else { blank };
    let progress = if metric.kind() == Kind::Toggle { Progress::default() } else { Progress::default().beside(u, w) };
    setting_row(p, metric.name(), label, hint, &progress, blank)
}

/// Rows of a list that is being read, in the room it took the last time, with or without `icons`. One that
/// is searched when it is long has a field above them then.
pub fn skeleton_items(p: Paint, key: &str, icons: bool, searched: bool, room: Option<Room>) -> Vec<El> {
    const WIDTHS: [f32; 3] = [128.0, 168.0, 104.0];
    let room = room.unwrap_or(Room { rows: WIDTHS.len(), height: WIDTHS.len() as f32 * TALL_ROW, low: 0 });
    if room.rows == 0 {
        // The line that says so.
        let note = skeleton_line(p, "note", type_::HINT, 168.0);
        return vec![row().key(safe(&format!("{key} reading"))).w_full().px(ROW_PAD).py(NOTE_PAD).child(note)];
    }
    // The field takes the first of the rows.
    let field = searched && room.rows > crate::pages::SEARCHED + 1;
    const FIELD: f32 = CONTROL + 2.0 * space::S2;
    let room = if field { Room { rows: room.rows - 1, height: room.height - FIELD, ..room } } else { room };
    // Those with one line have their own height, and the others share the rest.
    let is_low = |i: usize| u32::try_from(i).is_ok_and(|i| room.low.checked_shr(i).unwrap_or(0) & 1 == 1);
    let lows = (0..room.rows).filter(|&i| is_low(i)).count();
    let height = |i: usize| match room.rows - lows {
        0 => room.height / room.rows as f32,
        _ if is_low(i) => LOW_ROW,
        tall => (room.height - lows as f32 * LOW_ROW) / tall as f32,
    };
    let field = field.then(|| {
        let blank = skeleton(p, "field", 0.0, CONTROL).w_full();
        row().key(safe(&format!("{key} reading field"))).w_full().px(ROW_PAD).py(space::S2).child(blank)
    });
    let item = |i: usize| {
        let w = WIDTHS[i % WIDTHS.len()];
        // Both may be shorter where there is less room, instead of pushing the rest out of the card.
        let line = |key: &str, w: f32, h: f32| skeleton(p, key, w, h).w_full().max_w(w);
        let labels = col().key("labels").grow(1.0).min_w(0.0).shrink().gap(space::S2);
        let labels = labels.child(line("label", w, 12.0));
        let labels = labels.children((!is_low(i)).then(|| line("hint", w * 1.6, 10.0)));
        row()
            .key(safe(&format!("{key} reading {i}")))
            .w_full()
            .h(height(i))
            .px(ROW_PAD)
            .center_y()
            .children(icons.then(|| skeleton(p, "icon", ICON, ICON).radius(p.corner(radius::CONTROL)).mr(ICON_GAP)))
            .child(labels)
            .child(skeleton(p, "control", 56.0, 12.0).ml(space::S3))
    };
    field.into_iter().chain((0..room.rows).map(item)).collect()
}

/// Cards of a list that is being read, each with a heading and its settings, in the room they took the last
/// time.
pub fn skeleton_cards(u: &Ui, key: &str, room: Option<Room>) -> Vec<El> {
    const LABELS: [f32; 5] = [80.0, 88.0, 48.0, 64.0, 72.0];
    let p = u.p;
    let room = room.unwrap_or(Room { rows: 1, height: TALL_ROW + 4.0 * (LOW_ROW + 1.0), low: 0 });
    let settings = (room.height / room.rows.max(1) as f32 - TALL_ROW).max(0.0);
    let count = (settings / LOW_ROW).round() as usize;
    let line = |i: usize| {
        row()
            .key(safe(&format!("{key} reading {i}")))
            .w_full()
            .h(settings / count as f32 - p.hair)
            .px(ROW_PAD)
            .center_y()
            .justify_between()
            .child(skeleton(p, "label", LABELS[i % LABELS.len()], 12.0))
            .child(skeleton(p, "control", u.control_width(), CONTROL))
    };
    let card = |i: usize| {
        let heading = col().key("heading").w_full().h(TALL_ROW).px(ROW_PAD).justify_center().gap(space::S2);
        let heading = heading.child(skeleton(p, "label", 128.0, 12.0)).child(skeleton(p, "hint", 56.0, 10.0));
        rows(p, std::iter::once(heading).chain((0..count).map(line)).collect()).key(format!("unread-{i}"))
    };
    (0..room.rows).map(card).collect()
}

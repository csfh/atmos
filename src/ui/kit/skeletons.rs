//! What stands in for something that is being read.

use rune::tok::{TextStyle, space};
use rune::{El, LoopSpec, col, el, row, text};

use super::rows::{ICON, ICON_GAP, Progress, TALL_ROW, setting_row};
use super::segments::{segments, side_by_side};
use super::{CONTROL, ROW_PAD, SWITCH, Ui, safe};
use crate::metrics::{Kind, Metric, Unit};
use crate::prefs::Room;
use crate::theme::{Paint, radius, type_};

/// Makes `e` a placeholder for what is being read. Most readings are there at once, so it waits
/// a moment before it shows.
pub fn placeholder(p: Paint, e: El) -> El {
    const PULSE: LoopSpec = LoopSpec::opacity(2.0, 0.0, 0.5, 1.0);
    e.fill(p.t.control_track).role("image").label("Reading").looping(PULSE).enter_delay(0.15)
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

/// Rows of a list that is being read, in the room it took the last time, with or without `icons`. One that
/// is searched when it is long has a field above them then.
pub fn skeleton_items(p: Paint, key: &str, icons: bool, searched: bool, room: Option<Room>) -> Vec<El> {
    const WIDTHS: [f32; 3] = [128.0, 168.0, 104.0];
    let room = room.unwrap_or(Room { rows: WIDTHS.len(), height: WIDTHS.len() as f32 * TALL_ROW });
    if room.rows == 0 {
        // The line that says so.
        let note = skeleton_line(p, "note", type_::HINT, 168.0);
        return vec![row().key(safe(&format!("{key} reading"))).w_full().px(ROW_PAD).py(space::S2).child(note)];
    }
    // The field takes the first of the rows.
    let field = searched && room.rows > crate::pages::SEARCHED + 1;
    const FIELD: f32 = CONTROL + 2.0 * space::S2;
    let room = if field { Room { rows: room.rows - 1, height: room.height - FIELD } } else { room };
    let height = room.height / room.rows as f32;
    let field = field.then(|| {
        let blank = skeleton(p, "field", 0.0, CONTROL).w_full();
        row().key(safe(&format!("{key} reading field"))).w_full().px(ROW_PAD).py(space::S2).child(blank)
    });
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
            .children(icons.then(|| skeleton(p, "icon", ICON, ICON).radius(p.corner(radius::CONTROL)).mr(ICON_GAP)))
            .child(labels)
            .child(skeleton(p, "control", 56.0, 12.0).ml(space::S3))
    };
    field.into_iter().chain((0..room.rows).map(item)).collect()
}

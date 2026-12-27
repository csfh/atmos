//! Where the displays stand, to be dragged.

use rune::tok::{motion, space};
use rune::{Cursor, Drag, El, Key, KeyEvent, Mods, Phase, col, el, row, text};

use crate::arrange::{self, Screen};
use crate::metrics::{DisplaysConnectedRow, Metric, Work};
use crate::pages;
use crate::phrases::sentence;
use crate::state::{AppState, safe};
use crate::theme::{radius, type_};
use crate::ui::kit::{ROW_PAD, Ringed, Ui, card, skeleton_line, told_whole};

/// Words in as many lines as they need to be no wider than `room`.
fn lines(words: &str, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split(' ') {
        match lines.last_mut() {
            Some(line) if rune::text::advance(&format!("{line} {word}"), type_::CAPTION) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

const HEIGHT: f32 = 240.0;

/// What stays free around them, wherever one goes.
const EDGE: f32 = 8.0;

/// How near an edge has to be to another to line up with it.
const SNAP: f32 = 8.0;

/// Where the displays are, to be dragged to where they stand. One alone has nothing to be beside.
pub fn arrangement(u: &Ui) -> Option<El> {
    let (s, p) = (u.s, u.p);
    let rows = s.metrics.table::<DisplaysConnectedRow>();
    let framed = |ground: El, hint: El| {
        let hint = row().key("arrangement-hint").w_full().px(ROW_PAD).py(space::S2).child(hint.key("hint"));
        card(p).key("arrangement").clip_rounded(p.corner(radius::CARD)).child(ground).child(hint)
    };
    let ground = el().key("displays-ground").w_full().h(HEIGHT).fill(p.t.control_track);
    if rows.is_empty() && u.reading(Metric::DisplaysConnected) {
        // Its room, if there were several the last time.
        return pages::had_several_displays(s).then(|| framed(ground, skeleton_line(p, "hint", type_::HINT, 224.0)));
    }
    let now = arrange::screens(&rows);
    if now.len() < 2 {
        return None;
    }
    let work = s.hand.arranged.as_ref().filter(|a| a.from == now).map(|a| (a, s.metrics.work(&a.key)));
    let (shown, failed) = match work {
        Some((_, Some(Work::Failed(reason, _)))) => (now.clone(), Some(sentence(reason))),
        Some((moved, _)) => (moved.to.clone(), None),
        None => (now.clone(), None),
    };
    let busy = matches!(work, Some((_, Some(Work::Busy))));
    // One that is dragged farther doesn't cover the words below.
    let ground = ground.clip_rounded(0.0).children(Ground::new(u, &rows, now, shown, busy).screens());
    let hint = match failed {
        Some(reason) => {
            let words = text(reason.clone()).font(type_::HINT).color(p.danger).truncate();
            told_whole(u, words, "arrangement failed", &reason, type_::HINT).live_region(rune::LiveRegion::Polite)
        }
        None => {
            text("Drag the displays to match how they stand on your desk.").font(type_::HINT).color(p.t.text_secondary)
        }
    };
    Some(framed(u.needs_service("displays-ground", ground), hint))
}

/// The ground on which the displays are drawn.
struct Ground<'a> {
    u: &'a Ui<'a>,
    rows: &'a [DisplaysConnectedRow],
    /// How they are, and how they will be once atmosd has done what was asked for.
    now: Vec<Screen>,
    shown: Vec<Screen>,
    busy: bool,
    /// Where on it their origin is, and how large they are of what they are.
    origin: [f32; 2],
    scale: f32,
    /// The one that is dragged, and how far.
    held: Option<&'a (String, [f32; 2])>,
    /// How all would be if it were let go, seen from the first of the others.
    landing: Option<Vec<Screen>>,
}

/// From how far something is on the ground to how far that is among the displays.
fn points(by: [f32; 2], scale: f32) -> [i32; 2] {
    by.map(|v| (v / scale).round() as i32)
}

/// Where all of them are once this one is let go so far from its place.
fn let_go(all: &[Screen], name: &str, by: [f32; 2], scale: f32) -> Vec<Screen> {
    arrange::moved(all, name, points(by, scale), (SNAP / scale) as i32)
}

impl<'a> Ground<'a> {
    fn new(
        u: &'a Ui,
        rows: &'a [DisplaysConnectedRow],
        now: Vec<Screen>,
        shown: Vec<Screen>,
        busy: bool,
    ) -> Ground<'a> {
        let [left, top, right, bottom] = arrange::around(&shown).map(|v| v as f32);
        let [across, down] = arrange::reach(&shown).map(|v| v as f32);
        let scale = ((u.page / 2.0 - EDGE) / across).min((HEIGHT / 2.0 - EDGE) / down);
        let origin = [(u.page - (left + right) * scale) / 2.0, (HEIGHT - (top + bottom) * scale) / 2.0];
        let held = u.s.hand.held.as_ref().filter(|(name, _)| !busy && shown.iter().any(|s| s.name == *name));
        let landing = held.map(|(name, by)| {
            let next = let_go(&shown, name, *by, scale);
            let first = shown.iter().zip(&next).find(|(s, _)| s.name != *name);
            let over = first.map_or([0, 0], |(was, is)| [was.x - is.x, was.y - is.y]);
            next.into_iter().map(|n| Screen { x: n.x + over[0], y: n.y + over[1], ..n }).collect::<Vec<_>>()
        });
        Ground { u, rows, now, shown, busy, origin, scale, held, landing }
    }

    /// All that is on it, what lies above others last.
    fn screens(&self) -> Vec<El> {
        let p = self.u.p;
        let is_held = |s: &Screen| self.held.is_some_and(|(name, _)| *name == s.name);
        let (over, mut under): (Vec<_>, Vec<_>) = self.shown.iter().enumerate().partition(|(_, s)| is_held(s));
        // Tab goes through them from left to right.
        under.sort_by_key(|(_, s)| (s.x, s.y));
        // Where the one that is held goes when it is let go.
        let spot = self.landing.as_ref().and_then(|next| next.iter().find(|s| is_held(s)));
        let spot = spot
            .map(|s| self.place(s).key("landing").fill(p.accent.alpha(0.18)).border(p.hair, p.accent).a11y_hidden());
        let under = under.into_iter().map(|(i, at)| self.screen(i, at));
        under.chain(spot).chain(over.into_iter().map(|(i, at)| self.screen(i, at))).collect()
    }

    fn place(&self, s: &Screen) -> El {
        let at = [self.origin[0] + s.x as f32 * self.scale, self.origin[1] + s.y as f32 * self.scale];
        // A line of the ground stays between them.
        let size = [s.w, s.h].map(|v| (v as f32 * self.scale - 3.0).max(12.0));
        el().absolute(at[0] + 1.5, at[1] + 1.5).size(size[0], size[1]).radius(self.u.p.corner(6.0))
    }

    fn screen(&self, i: usize, at: &Screen) -> El {
        let p = self.u.p;
        let by = self.held.filter(|(name, _)| *name == at.name).map(|(_, by)| *by);
        let row = self.rows.iter().find(|row| row.name == at.name);
        let name = row.map_or(at.name.clone(), |row| row.called.clone());
        // While one is held the others show how they will be.
        let spot = self.landing.as_ref().filter(|_| by.is_none()).and_then(|next| next.get(i)).unwrap_or(at);
        let key = safe(&format!("display {}", at.name));
        let words = self.words(&name, spot);
        let mut one = self
            .place(spot)
            .key(key.clone())
            .role("button")
            .label(name)
            .description("The arrow keys move it.")
            .focusable(true)
            .ringed(p, &key)
            .motion(motion::SNAPPY)
            .fill(p.raised)
            .border(p.hair, p.t.card_border)
            .child(words);
        if let Some([dx, dy]) = by {
            // It stays in sight when the pointer leaves the drawing.
            let stay = |by: f32, from: f32, long: f32, room: f32| by.clamp(-from, (room - from - long).max(-from));
            let [x, y, w, h] = [at.x, at.y, at.w, at.h].map(|v| v as f32 * self.scale);
            let dx = stay(dx, self.origin[0] + x, w, self.u.page);
            let dy = stay(dy, self.origin[1] + y, h, HEIGHT);
            one = one.offset(dx, dy).border(2.0, p.accent).shadow(4.0, 12.0, p.t.shadow);
        }
        if self.busy { one } else { self.movable(one, at, by.is_some()) }
    }

    /// The name of a display, in the middle of it.
    fn words(&self, name: &str, spot: &Screen) -> El {
        let p = self.u.p;
        // Rune doesn't center what it wraps.
        let room = (spot.w as f32 * self.scale - 3.0 - 2.0 * space::S1).max(0.0);
        let words = lines(name, room).into_iter().enumerate().map(|(i, line)| {
            text(line).key(format!("name-{i}")).font(type_::CAPTION).color(p.t.text).max_w(room).truncate()
        });
        let words = col().key("name").items_center().a11y_hidden().children(words);
        // Clipped in here: a clip on the display itself would take its focus ring as well.
        row().key("within").w_full().h_full().center().clip_rounded(p.corner(6.0)).child(words)
    }

    /// Lets the pointer drag it and the arrow keys move it.
    fn movable(&self, one: El, at: &Screen, held: bool) -> El {
        let scale = self.scale;
        let (all, own, from) = (self.shown.clone(), at.name.clone(), self.now.clone());
        let hand = if held { Cursor::Grabbing } else { Cursor::Grab };
        let one = one.hover(self.u.p.t.hover).cursor(hand);
        let one = one.on_drag(move |s: &mut AppState, d: &mut Drag, tx| match d.phase {
            Phase::Down => {}
            Phase::Move => {
                s.hand.held = Some((own.clone(), [d.dx, d.dy]));
                tx.instant();
            }
            Phase::Up => {
                let dropped = s.hand.held.take().filter(|_| !d.cancelled());
                let Some((name, by)) = dropped else { return };
                let next = let_go(&all, &name, by, scale);
                if next != all {
                    s.arrange(from.clone(), next);
                }
            }
        });
        let (all, own, from) = (self.shown.clone(), at.name.clone(), self.now.clone());
        one.on_key(move |s: &mut AppState, ev: &KeyEvent, _| {
            let way = match ev.key {
                Key::Left => [-1, 0],
                Key::Right => [1, 0],
                Key::Up => [0, -1],
                Key::Down => [0, 1],
                _ => return false,
            };
            if ev.mods != Mods::default() {
                return false;
            }
            if let Some(next) = arrange::stepped(&all, &own, way) {
                s.arrange(from.clone(), next);
            }
            true
        })
    }
}

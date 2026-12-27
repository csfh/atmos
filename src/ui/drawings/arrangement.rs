//! Where the displays stand, to be dragged.

use rune::tok::{motion, space};
use rune::{Cursor, El, col, el, row, text};

use crate::arrange::{self, Screen};
use crate::metrics::{DisplaysConnectedRow, Metric, Work};
use crate::pages;
use crate::state::AppState;
use crate::theme::{radius, type_};
use crate::ui::kit::{ROW_PAD, Ringed, Ui, card, safe, sentence, skeleton_line, told_whole};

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

/// Where the displays are, to be dragged to where they stand. One alone has nothing to be beside.
pub fn arrangement(u: &Ui) -> Option<El> {
    const HEIGHT: f32 = 240.0;
    /// What stays free around them, wherever one goes.
    const EDGE: f32 = 8.0;
    /// How near an edge has to be to another to line up with it.
    const SNAP: f32 = 8.0;
    let (s, p) = (u.s, u.p);
    let rows = s.metrics.table::<DisplaysConnectedRow>();
    let now = arrange::screens(&rows);
    let framed = |ground: El, hint: El| {
        let hint = row().key("arrangement-hint").w_full().px(ROW_PAD).py(space::S2).child(hint.key("hint"));
        card(p).key("arrangement").clip_rounded(p.corner(radius::CARD)).child(ground).child(hint)
    };
    let ground = el().key("displays-ground").w_full().h(HEIGHT).fill(p.t.control_track);
    if rows.is_empty() && u.reading(Metric::DisplaysConnected) {
        // Its room, if there were several the last time.
        return pages::had_several_displays(s).then(|| framed(ground, skeleton_line(p, "hint", type_::HINT, 224.0)));
    }
    if now.len() < 2 {
        return None;
    }
    let work = s.hand.arranged.as_ref().filter(|a| a.from == now).map(|a| (a, s.metrics.work(&a.key)));
    let busy = matches!(work, Some((_, Some(Work::Busy))));
    let (shown, failed) = match work {
        Some((_, Some(Work::Failed(reason)))) => (now.clone(), Some(sentence(reason))),
        Some((moved, _)) => (moved.to.clone(), None),
        None => (now.clone(), None),
    };

    let width = u.page;
    let [left, top, right, bottom] = arrange::around(&shown).map(|v| v as f32);
    let [across, down] = arrange::reach(&shown).map(|v| v as f32);
    let scale = ((width / 2.0 - EDGE) / across).min((HEIGHT / 2.0 - EDGE) / down);
    let origin = [(width - (left + right) * scale) / 2.0, (HEIGHT - (top + bottom) * scale) / 2.0];
    let points = move |by: [f32; 2]| by.map(|v| (v / scale).round() as i32);
    let snap = (SNAP / scale) as i32;

    let held = s.hand.held.as_ref().filter(|(name, _)| !busy && shown.iter().any(|s| s.name == *name));
    // While one is held the others show how they will be, seen from the first of them.
    let landing = held.map(|(name, by)| {
        let next = arrange::moved(&shown, name, points(*by), snap);
        let first = shown.iter().zip(&next).find(|(s, _)| s.name != *name);
        let over = first.map_or([0, 0], |(was, is)| [was.x - is.x, was.y - is.y]);
        next.into_iter().map(|n| Screen { x: n.x + over[0], y: n.y + over[1], ..n }).collect::<Vec<_>>()
    });
    let place = |s: &Screen| {
        let at = [origin[0] + s.x as f32 * scale, origin[1] + s.y as f32 * scale];
        // A line of the ground stays between them.
        let size = [s.w, s.h].map(|v| (v as f32 * scale - 3.0).max(12.0));
        el().absolute(at[0] + 1.5, at[1] + 1.5).size(size[0], size[1]).radius(p.corner(6.0))
    };
    let screen = |(i, at): (usize, &Screen)| {
        let by = held.filter(|(name, _)| *name == at.name).map(|(_, by)| *by);
        let row = rows.iter().find(|row| row.name == at.name);
        let name = row.map_or(at.name.clone(), |row| pages::display_name(row, &rows));
        let spot = landing.as_ref().filter(|_| by.is_none()).and_then(|next| next.get(i)).unwrap_or(at);
        let key = safe(&format!("display {}", at.name));
        // Rune doesn't center what it wraps.
        let room = (spot.w as f32 * scale - 3.0 - 2.0 * space::S1).max(0.0);
        let words = lines(&name, room).into_iter().enumerate().map(|(i, line)| {
            text(line).key(format!("name-{i}")).font(type_::CAPTION).color(p.t.text).max_w(room).truncate()
        });
        let words = col().key("name").items_center().a11y_hidden().children(words);
        // Clipped in here: a clip on the display itself would take its focus ring as well.
        let words = rune::row().key("within").w_full().h_full().center().clip_rounded(p.corner(6.0)).child(words);
        let mut one = place(spot)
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
            let dx = stay(dx, origin[0] + at.x as f32 * scale, at.w as f32 * scale, width);
            let dy = stay(dy, origin[1] + at.y as f32 * scale, at.h as f32 * scale, HEIGHT);
            one = one.offset(dx, dy).border(2.0, p.accent).shadow(4.0, 12.0, p.t.shadow);
        }
        if busy {
            return one;
        }
        let (all, own, from) = (shown.clone(), at.name.clone(), now.clone());
        let hand = if by.is_some() { Cursor::Grabbing } else { Cursor::Grab };
        let one =
            one.hover(p.t.hover).cursor(hand).on_drag(move |s: &mut AppState, d: &mut rune::Drag, tx| match d.phase {
                rune::Phase::Down => {}
                rune::Phase::Move => {
                    s.hand.held = Some((own.clone(), [d.dx, d.dy]));
                    tx.instant();
                }
                rune::Phase::Up => {
                    let dropped = s.hand.held.take().filter(|_| !d.cancelled());
                    let Some((name, by)) = dropped else { return };
                    let next = arrange::moved(&all, &name, points(by), snap);
                    if next != all {
                        s.arrange(from.clone(), next);
                    }
                }
            });
        let (all, own, from) = (shown.clone(), at.name.clone(), now.clone());
        one.on_key(move |s: &mut AppState, ev: &rune::KeyEvent, _| {
            let way = match ev.key {
                rune::Key::Left => [-1, 0],
                rune::Key::Right => [1, 0],
                rune::Key::Up => [0, -1],
                rune::Key::Down => [0, 1],
                _ => return false,
            };
            if ev.mods != rune::Mods::default() {
                return false;
            }
            if let Some(next) = arrange::stepped(&all, &own, way) {
                s.arrange(from.clone(), next);
            }
            true
        })
    };
    let is_held = |s: &Screen| held.is_some_and(|(name, _)| *name == s.name);
    let (over, mut under): (Vec<_>, Vec<_>) = shown.iter().enumerate().partition(|(_, s)| is_held(s));
    // Tab goes through them from left to right.
    under.sort_by_key(|(_, s)| (s.x, s.y));
    // Where the one that is held goes when it is let go.
    let spot = landing.as_ref().and_then(|next| next.iter().find(|s| is_held(s)));
    let spot = spot.map(|s| place(s).key("landing").fill(p.accent.alpha(0.18)).border(p.hair, p.accent).a11y_hidden());
    let ground = ground
        // One that is dragged farther doesn't cover the words below.
        .clip_rounded(0.0)
        .children(under.into_iter().map(&screen))
        .children(spot)
        .children(over.into_iter().map(&screen));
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

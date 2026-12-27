//! Rows that can be dragged to another place among them.

use std::rc::Rc;

use rune::{Anim, Cursor, Drag, El, Key, KeyEvent, Mods, Phase, Tx};

use super::{TALL_ROW, Ui};
use crate::state::{AppState, Carried, page_key};
use crate::theme::{Paint, radius};

type Placed = Rc<dyn Fn(&mut AppState, usize, usize)>;

/// The rows of one list, by their keys, and the one of them that is dragged.
pub struct Moving {
    keys: Vec<String>,
    /// Each with the line below it. Empty if there is only one.
    heights: Vec<f32>,
    held: Option<(usize, Vec<f32>)>,
    /// How far the lines above them are from their own places meanwhile. Empty unless one is dragged.
    pub lines: Vec<f32>,
    placed: Placed,
}

impl Moving {
    /// `placed` has the row at one place go to another, once it is let go.
    pub fn of(u: &Ui, keys: Vec<String>, placed: impl Fn(&mut AppState, usize, usize) + 'static) -> Moving {
        let height = |key: &String| u.cx.layout_size(key).map_or(TALL_ROW, |[_, h]| h) + u.p.hair;
        let heights: Vec<f32> = if keys.len() > 1 { keys.iter().map(height).collect() } else { Vec::new() };
        let held = u.s.hand.carried.as_ref().filter(|_| !heights.is_empty());
        let held = held.and_then(|held| Some((keys.iter().position(|key| *key == held.key)?, held.by())));
        let held = held.map(|(at, by)| (at, carried(&heights, at, by)));
        let lines = held.as_ref().map(|(at, (to, _))| lines(&heights, *at, *to)).unwrap_or_default();
        let held = held.map(|(at, (_, from_own))| (at, from_own));
        Moving { keys, heights, held, lines, placed: Rc::new(placed) }
    }

    /// Whether there is another place to go to.
    pub fn can(&self) -> bool {
        !self.heights.is_empty()
    }

    /// The icon of a row is its handle: a finger on the rest scrolls the page.
    pub fn handle(&self, u: &Ui, at: usize, icon: El) -> El {
        /// How far the pointer goes before that is no press any more.
        const DRAG: f32 = 5.0;
        if !self.can() {
            return icon;
        }
        let (heights, zoom, placed) = (self.heights.clone(), u.zoom, self.placed.clone());
        // As if the page weren't scrolled.
        let place = |key: &str| u.cx.layout_with(key, |[_, y, _, h]| [y, h]).unwrap_or_default();
        let ([page, room], [top, height]) = (place(&page_key(u.s.active_hub)), place(&self.keys[at]));
        let above: f32 = heights[..at].iter().sum();
        let reach = [-above, heights[at + 1..].iter().sum()];
        let key = self.keys[at].clone();
        let lifted = Carried { key, dy: 0.0, scrolled: [0.0; 2], top: top - page, height, reach, room, at: None };
        let hand =
            if self.held.as_ref().is_some_and(|(held, _)| *held == at) { Cursor::Grabbing } else { Cursor::Grab };
        icon.cursor(hand).on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {}
            Phase::Move => {
                if s.hand.carried.is_some() || d.dy.abs() > DRAG {
                    let from = s.scroll.at.get()[0];
                    let held = s.hand.carried.get_or_insert_with(|| Carried { scrolled: [from; 2], ..lifted.clone() });
                    held.dy = d.dy / zoom;
                    // The others step aside. This one is where the pointer is.
                    tx.animated();
                }
            }
            Phase::Up => {
                let Some(held) = s.hand.carried.take() else { return };
                s.hand.dropped = true;
                if !d.cancelled() {
                    placed(s, at, carried(&heights, at, held.by()).0);
                }
            }
        })
    }

    /// A row where it is now: under the pointer, or out of the way of the one that is.
    pub fn place(&self, p: Paint, at: usize, row: El) -> El {
        let Some((held, from_own)) = &self.held else { return row };
        let row = row.offset(0.0, from_own[at]);
        if *held != at {
            return row;
        }
        row.offset_motion(Anim::INSTANT)
            .raise()
            .radius(p.corner(radius::CONTROL))
            .fill(p.menu)
            .shadow(4.0, 12.0, p.t.shadow)
    }
}

/// How far from its own place the line above each row is while the one `at` a place would go `to` another. As high
/// as the row is that it is below then, which may be higher or lower than the one that was there.
fn lines(heights: &[f32], at: usize, to: usize) -> Vec<f32> {
    let line = |i: usize| match i {
        _ if at < i && i <= to => heights[i] - heights[at],
        _ if to < i && i <= at => heights[at] - heights[i - 1],
        _ => 0.0,
    };
    (0..heights.len()).map(line).collect()
}

/// Alt with an arrow moves the row that has the keyboard up (-1) or down (1).
pub fn by_keys(
    moves: impl Fn(&mut AppState, isize, &mut Tx) + 'static,
) -> impl Fn(&mut AppState, &KeyEvent, &mut Tx) -> bool + 'static {
    move |s, ev, tx| {
        let by = match ev.key {
            Key::Up => -1,
            Key::Down => 1,
            _ => return false,
        };
        if ev.mods != (Mods { alt: true, ..Mods::default() }) {
            return false;
        }
        moves(s, by, tx);
        true
    }
}

/// Where a row goes that is dragged `by` from its place `at` among rows of these heights: the place it takes if
/// it is let go, and how far from their own each is meanwhile. It stays among them.
fn carried(heights: &[f32], at: usize, by: f32) -> (usize, Vec<f32>) {
    let mut from_own = vec![0.0; heights.len()];
    let (above, below) = (heights[..at].iter().sum::<f32>(), heights[at + 1..].iter().sum::<f32>());
    let by = by.clamp(-above, below);
    let (mut to, mut passed) = (at, 0.0);
    // Past the middle of another, it takes the place of that.
    let mut passes = |i: usize| {
        let past = by.abs() > passed + heights[i] / 2.0;
        if past {
            passed += heights[i];
            from_own[i] = -heights[at].copysign(by);
            to = i;
        }
        past
    };
    if by > 0.0 {
        let _ = (at + 1..heights.len()).all(&mut passes);
    } else {
        let _ = (0..at).rev().all(&mut passes);
    }
    from_own[at] = by;
    (to, from_own)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines are between the rows wherever those are.
    #[test]
    fn lines_go_along_with_the_rows() {
        let heights = [40.0, 60.0, 80.0];
        let tops = |heights: &[f32]| (0..heights.len()).map(|i| heights[..i].iter().sum()).collect::<Vec<f32>>();
        for at in 0..3 {
            for to in 0..3 {
                let mut moved = heights.to_vec();
                let own = moved.remove(at);
                moved.insert(to, own);
                let lines = lines(&heights, at, to);
                let now: Vec<_> = tops(&heights).iter().zip(&lines).map(|(top, by)| top + by).collect();
                assert_eq!(now, tops(&moved), "{at} to {to}");
            }
        }
    }

    /// Whoever is dragged past the middle of another takes its place, however high they are, and nobody leaves
    /// the list.
    #[test]
    fn rows_step_aside_for_the_one_that_is_dragged() {
        let heights = [40.0, 60.0, 80.0];
        for (at, by, to, from_own) in [
            (0, 0.0, 0, [0.0, 0.0, 0.0]),
            (0, 29.0, 0, [29.0, 0.0, 0.0]),
            (0, 31.0, 1, [31.0, -40.0, 0.0]),
            (0, 101.0, 2, [101.0, -40.0, -40.0]),
            (0, 900.0, 2, [140.0, -40.0, -40.0]),
            (0, -50.0, 0, [0.0, 0.0, 0.0]),
            (1, -21.0, 0, [60.0, -21.0, 0.0]),
            (2, -81.0, 0, [80.0, 80.0, -81.0]),
            (2, -900.0, 0, [80.0, 80.0, -100.0]),
        ] {
            assert_eq!(carried(&heights, at, by), (to, from_own.to_vec()), "{at} by {by}");
        }
    }
}
